import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { box, open, SHOTS } from './support/elements'
import { GALLERY } from './support/gallery'

const PHONE = 375
const DESK = 1440
const FINGER = 44
const CASES = ['asking', 'sharing', 'callouts', 'phone', 'tasks', 'files', 'days', 'labels', 'labels-open', 'secret', 'ribbon', 'pages', 'entries-week', 'entries-month', 'entries-list', 'crew', 'guests']

test.use({ baseURL: GALLERY })

test.beforeAll(() => {
  mkdirSync(SHOTS, { recursive: true })
})

const PICTURE = '<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><path fill="#2563eb" d="M0 0h64v64H0z"/><path fill="#f59e0b" d="M0 32h64v32H0z"/></svg>'

test.beforeEach(({ page }) => page.route('**/thumbnail*', (route) => route.fulfill({ contentType: 'image/svg+xml', body: PICTURE })))

const inside = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)

for (const theme of ['light', 'dark'])
  for (const name of CASES)
    test(`${name} fits a phone and a desk, ${theme}`, async ({ page }, info) => {
      for (const width of [PHONE, DESK]) {
        await open(page, name, width, theme)
        if (name === 'ribbon' && width === PHONE) await page.getByRole('button', { name: 'Tools' }).click()
        if (name === 'labels') await page.getByRole('button', { name: 'Labels' }).click()
        if (name === 'crew') await page.getByRole('button', { name: 'More' }).click()
        if (name.startsWith('entries')) await expect(page.locator('[data-occ]').first()).toBeVisible()
        if (name === 'guests') await page.getByRole('combobox', { name: 'Guests' }).fill('cr')
        if (name === 'days') await expect(page.getByRole('textbox', { name: 'From' })).toBeFocused()
        await page.evaluate(() => Promise.all(document.getAnimations().map((one) => one.finished.catch(() => undefined))))
        expect(await inside(page)).toBe(true)
        await page.screenshot({ path: `${SHOTS}/kit-${name}-${width}-${theme}-${info.project.name}.png` })
      }
    })

test('a dialog says no and closes in the words of the app', async ({ page }) => {
  await open(page, 'asking', DESK)
  await expect(page.getByRole('dialog').getByRole('button')).toHaveText(['Stay moored', 'Leave'])
  await open(page, 'sharing', DESK)
  await page.getByRole('dialog').getByRole('button', { name: 'Done' }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
})

test('the button of a callout stands clear of its text', async ({ page }) => {
  await open(page, 'callouts', PHONE)
  const textEnd = await page.getByText('Berths may be too shallow at low tide.').evaluate((holder) => {
    const words = document.createRange()
    words.selectNodeContents([...holder.childNodes].find((node) => node instanceof Text) ?? holder)
    return words.getBoundingClientRect().bottom
  })
  const button = await box(page.getByRole('button', { name: 'Get new ones' }))
  expect(button.y - textEnd).toBeGreaterThanOrEqual(8)
})

test('on a phone a row tells all it says, and a wide action has a line of its own', async ({ page }) => {
  await open(page, 'phone', PHONE)
  const said = page.getByText('Mira Holt asks you', { exact: false })
  expect((await box(said)).height).toBeGreaterThan(20)
  const wide = await box(page.getByRole('button', { name: 'Take over the berths' }))
  expect(wide.y).toBeGreaterThanOrEqual((await box(said)).y + (await box(said)).height)
  const short = await box(page.getByRole('button', { name: 'Join' }))
  expect(short.y).toBeLessThan((await box(page.getByText('Eleven people'))).y + 16)
})

test('a long status in a table is cut and told in full', async ({ page }) => {
  await open(page, 'phone', PHONE)
  const cell = page.getByRole('cell', { name: 'Waiting for the approval of the harbour master' })
  const tag = cell.locator('[data-slot=tag]')
  expect((await box(tag)).width).toBeLessThanOrEqual((await box(cell)).width)
  await expect(tag.getByTitle('Waiting for the approval of the harbour master')).toBeVisible()
  const table = page.locator('[data-slot=data-table] .scroll-thin')
  expect(await table.evaluate((holder) => holder.scrollWidth - holder.clientWidth)).toBeLessThanOrEqual(0)
  await tag.click()
  await expect(page.getByRole('dialog', { name: 'State' })).toHaveText('Waiting for the approval of the harbour master')
  await page.keyboard.press('Escape')
  await page.getByText('free').click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
})

test('a title is typed where it stands and the row keeps the keys', async ({ page }) => {
  await open(page, 'tasks', DESK)
  const row = page.getByRole('listitem').filter({ hasText: 'Order the rope' })
  await row.getByRole('button', { name: 'Order the rope', exact: true }).click()
  const field = page.getByRole('textbox', { name: 'Order the rope' })
  await expect(field).toBeFocused()
  await page.keyboard.type(' today')
  await page.keyboard.press('Enter')
  const title = page.getByRole('button', { name: 'Order the rope today', exact: true })
  await expect(title).toBeFocused()
  await page.keyboard.press('F2')
  await page.keyboard.type(' or not')
  await page.keyboard.press('Escape')
  await expect(title).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('button', { name: /^Ask Mira/ })).toBeFocused()
})

test('a date ends at the edge until its row is pointed at, and a star has no box', async ({ page, browserName }) => {
  await open(page, 'tasks', DESK)
  const row = page.getByRole('listitem').filter({ hasText: 'Order the rope' })
  const gap = async () => {
    const [whole, date] = [await box(row), await box(row.locator('time'))]
    return whole.x + whole.width - date.x - date.width
  }
  expect(await gap()).toBeLessThanOrEqual(13)
  await row.hover()
  await expect(row.getByRole('button', { name: 'Plan' })).toBeInViewport()
  expect(await gap()).toBeGreaterThan(60)
  await page.mouse.move(0, 0)
  await row.getByRole('button', { name: 'Order the rope', exact: true }).focus()
  if (browserName !== 'webkit') {
    await page.keyboard.press('Tab')
    await expect(row.getByRole('button', { name: 'Star' })).toBeFocused()
  }
  const star = page.getByRole('button', { name: 'Star', pressed: true })
  expect(await star.evaluate((button) => getComputedStyle(button).backgroundColor)).toBe('rgba(0, 0, 0, 0)')
})

test('a file stands with its sign or a small picture and its menu leads to Files', async ({ page }) => {
  await open(page, 'files', PHONE)
  const row = (name: string) => page.getByRole('list', { name: 'Files', exact: true }).getByRole('listitem').filter({ hasText: name })
  await expect(row('Crew plan').locator('[data-kind=text]')).toBeVisible()
  await expect(row('Berths').locator('[data-kind=pdf]')).toBeVisible()
  const picture = await box(row('North quay').locator('img'))
  expect([picture.width, picture.height]).toEqual([20, 20])
  await expect(row('North quay').getByRole('link')).toHaveAttribute('href', /\/files\/search\?q=North\+quay\.jpg&open=8/)
  await row('North quay').hover()
  await row('North quay').getByRole('button', { name: 'Actions of North quay.jpg' }).click()
  await expect(page.getByRole('menuitem')).toHaveText(['Open in Files', 'Remove'])
})

test('a date is never cut, however little room its row has', async ({ page }) => {
  await open(page, 'days', PHONE)
  const field = page.getByRole('textbox', { name: 'From' })
  await expect(field).toBeFocused()
  expect(await field.evaluate((input) => input.scrollWidth - input.clientWidth)).toBeLessThanOrEqual(0)
  const row = page.locator('[data-slot=row]').filter({ has: field })
  expect(await row.evaluate((holder) => holder.scrollWidth - holder.clientWidth)).toBeLessThanOrEqual(0)
})

test('a finger has 44 pixels on every button', async ({ browser, browserName }, info) => {
  test.skip(browserName === 'firefox', 'it draws no phone')
  const phone = await browser.newContext({ baseURL: GALLERY, hasTouch: true, isMobile: true, viewport: { width: PHONE, height: 844 } })
  const page = await phone.newPage()
  await open(page, 'phone', PHONE)
  const reach = await page.getByRole('button', { name: 'Save' }).evaluate((button, finger) => {
    const { x, y, width, height } = button.getBoundingClientRect()
    const edge = finger / 2 - 1
    return [-edge, edge].every((step) => button.contains(document.elementFromPoint(x + width / 2, y + height / 2 + step)))
  }, FINGER)
  await page.screenshot({ path: `${SHOTS}/kit-touched-${info.project.name}.png` })
  expect(reach).toBe(true)
  expect((await box(page.getByRole('listitem').filter({ hasText: 'Stores' }))).height).toBeGreaterThanOrEqual(FINGER)
  await phone.close()
})

test('on a phone the name of a group stands above its tools', async ({ page }) => {
  await open(page, 'ribbon', PHONE)
  await page.getByRole('button', { name: 'Tools' }).click()
  const group = page.getByRole('group', { name: 'Text' })
  const name = await box(group.getByText('Text', { exact: true }))
  expect(name.y + name.height).toBeLessThanOrEqual((await box(group.getByRole('button', { name: 'Bold' }))).y)
})

test('labels that only some have show a dash', async ({ page }) => {
  await open(page, 'labels-open', DESK)
  const pilots = page.getByRole('option', { name: 'pilots' })
  await expect(pilots).toHaveAttribute('aria-checked', 'mixed')
  await expect(page.getByRole('option', { name: 'ports' })).toHaveAttribute('aria-selected', 'true')
})

const row = (page: Page, name: string) => page.getByRole('treeitem', { name, exact: true })

test('a tree of 5,000 pages opens at the current one and draws what is in sight', async ({ page }) => {
  await open(page, 'pages', DESK)
  await expect(row(page, 'Quay 30, berth 50')).toHaveAttribute('aria-current', 'page')
  expect(await page.getByRole('treeitem').count()).toBeLessThan(120)
  await expect(row(page, 'Quay 30, berth 50')).toHaveAttribute('aria-posinset', '50')
  await expect(row(page, 'Quay 30, berth 50')).toHaveAttribute('aria-setsize', '99')
  await expect(row(page, 'Quay 30, berth 50')).toHaveAttribute('aria-level', '2')
})

const rowsInSight = () => [...document.querySelectorAll('[role=treeitem]')].filter((each) => each.getBoundingClientRect().bottom > 0 && each.getBoundingClientRect().top < innerHeight).length

test('a long tree is never empty while it opens, opens again or jumps', async ({ page }) => {
  await page.addInitScript(`globalThis.seen = []; const look = () => { globalThis.seen.push((${rowsInSight.toString()})()); requestAnimationFrame(look) }; requestAnimationFrame(look)`)
  await open(page, 'pages', DESK)
  await page.reload()
  await expect(row(page, 'Quay 30, berth 40')).toBeInViewport()
  await expect(row(page, 'Quay 30, berth 60')).toBeInViewport()
  await row(page, 'Quay 30, berth 50').focus()
  await page.keyboard.press('End')
  await expect(row(page, 'Quay 50')).toBeInViewport()
  await page.keyboard.press('Home')
  await expect(row(page, 'Quay 1')).toBeInViewport()
  const seen = await page.evaluate<number[]>('globalThis.seen')
  expect(Math.min(...seen.filter((count) => count > 0))).toBeGreaterThan(20)
})

test('the keys walk a long tree from end to end, and a wheel draws what comes', async ({ page }) => {
  await open(page, 'pages', DESK)
  await row(page, 'Quay 30, berth 50').focus()
  await page.keyboard.press('ArrowDown')
  await expect(row(page, 'Quay 30, berth 51')).toBeFocused()
  await page.keyboard.press('End')
  await expect(row(page, 'Quay 50')).toBeFocused()
  await expect(row(page, 'Quay 50')).toBeInViewport()
  await page.keyboard.press('Home')
  await expect(row(page, 'Quay 1')).toBeFocused()
  await row(page, 'Quay 1').hover()
  await page.mouse.wheel(0, 1500)
  await expect.poll(async () => page.getByRole('treeitem').evaluateAll((rows) => rows.some((each) => each.getBoundingClientRect().bottom > innerHeight - 60))).toBe(true)
})

test('an entry of a calendar has its icon, and keeps its title where there is no room for both', async ({ page }) => {
  await open(page, 'entries-week', DESK)
  const entry = (title: string) => page.locator('[data-occ]').filter({ hasText: title })
  for (const title of ['Lea is on leave', 'Call the pilots', 'Handover']) await expect(entry(title).locator('svg')).toBeVisible()
  for (const title of ['Crane', 'Ropes', 'Paint']) {
    await expect(entry(title).getByText(title)).toBeVisible()
    await expect(entry(title).locator('svg')).toBeHidden()
  }
  await open(page, 'entries-list', PHONE)
  await expect(entry('Lea is on leave').first().locator('svg')).toBeVisible()
})

test('a round picture of a row stays small on a phone, and the row is as high as a finger needs', async ({ browser, browserName }) => {
  test.skip(browserName === 'firefox', 'it draws no phone')
  const phone = await browser.newContext({ baseURL: GALLERY, hasTouch: true, isMobile: true, viewport: { width: PHONE, height: 844 } })
  const page = await phone.newPage()
  await open(page, 'crew', PHONE)
  const row = page.getByRole('listitem').filter({ hasText: 'Mira Holt' })
  expect((await box(row.locator('[data-lead]'))).width).toBe(28)
  expect((await box(row)).height).toBeGreaterThanOrEqual(FINGER)
  expect((await box(row)).height).toBeLessThanOrEqual(FINGER + 2)
  await phone.close()
})

test('an entry of a menu that leads somewhere opens in a tab of its own with the middle button or a key', async ({ page, context, browserName }) => {
  await open(page, 'crew', DESK)
  await page.getByRole('button', { name: 'More' }).click()
  const opened = context.waitForEvent('page')
  await page.getByRole('menuitem', { name: 'Berth' }).click(browserName === 'webkit' ? { modifiers: ['ControlOrMeta'] } : { button: 'middle' })
  expect((await opened).url()).toContain('/berths/4')
})

test('a long tree opens at the current page although the stylesheet comes late', async ({ page }) => {
  await page.route('**/*.css', async (route) => {
    await new Promise((done) => setTimeout(done, 1500))
    await route.continue()
  })
  await open(page, 'pages', DESK)
  await expect(row(page, 'Quay 30, berth 50')).toBeInViewport()
  await expect(row(page, 'Quay 1')).toHaveCount(0)
})

test('the dot of an entry in the agenda stands beside its title', async ({ page }) => {
  for (const width of [PHONE, DESK]) {
    await open(page, 'entries-list', width)
    const entry = page.locator('[data-occ]').filter({ hasText: 'Handover' }).first()
    await expect(entry).toBeVisible()
    const [dot, title] = [await box(entry.locator('.rounded-full')), await box(entry.getByText('Handover', { exact: true }).first())]
    expect(Math.abs(dot.y + dot.height / 2 - (title.y + title.height / 2))).toBeLessThanOrEqual(1)
  }
})

test('on a phone the name of a new folder has the whole width, with its button below', async ({ page }) => {
  await page.route('**/account/app-files/**', (route) => route.fulfill({ json: { entries: [], next: null } }))
  for (const theme of ['light', 'dark']) {
    await page.setViewportSize({ width: PHONE, height: 844 })
    await page.goto(`/elements.html?case=folder&lang=de&theme=${theme}`)
    const name = page.getByRole('textbox', { name: 'Neuer Ordner in Meine Dateien' })
    const button = page.getByRole('button', { name: 'Erstellen und Änderungen erlauben' })
    await expect(name).toBeVisible()
    await page.screenshot({ path: `../artifacts/ui/elements/kit-folder-${PHONE}-${theme}.png` })
    const [field, below, label] = [await box(name), await box(button), await box(page.getByText('Neuer Ordner in Meine Dateien'))]
    expect(field.width).toBeGreaterThan(240)
    expect(below.y).toBeGreaterThanOrEqual(field.y + field.height)
    expect(label.height).toBeLessThan(24)
    expect(label.y + label.height).toBeLessThanOrEqual(field.y + 1)
  }
})
