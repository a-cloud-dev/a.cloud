import type { Page, TestInfo } from '@playwright/test'
import { expect, test } from './fixtures'
import { putFile, rootFolderId, row, signIn, xsrf } from './helpers'
import { faultsOf } from './support/faults'
import { openPairShelf } from './support/probe'
import { sentBy } from './support/sent'
import { install, type Shelf } from './support/shelf'

test.use({ actionTimeout: 30_000, world: 'beginning' })
test.describe.configure({ mode: 'serial' })

const WIDTHS = [
  { width: 1440, height: 900 },
  { width: 390, height: 844 },
] as const

let shelf: Shelf

test.beforeAll(async ({ browser, cloud }) => {
  test.setTimeout(900_000)
  shelf = await openPairShelf()
  const context = await browser.newContext({ baseURL: cloud.url, locale: 'en-US', storageState: cloud.admin })
  const page = await context.newPage()
  page.setDefaultTimeout(30_000)
  await signIn(page)
  await shelf.add(page)
  await shelf.trust(page)
  await install(page, 'letters')
  await install(page, 'planner')
  await context.close()
})

test.afterAll(() => shelf.close())

const picture = (page: Page, info: TestInfo, name: string, width: number) => page.screenshot({ path: info.outputPath(`${name}-${width}.png`), animations: 'disabled' })

async function writeLetter(page: Page, subject: string): Promise<void> {
  await page.goto('/apps/letters/new')
  await page.getByLabel('Subject').fill(subject)
  await page.getByLabel('To', { exact: true }).fill('lena@example.com')
  await page.getByLabel('Text').fill('Shall we meet about the offer?')
  await page.getByRole('button', { name: 'Send', exact: true }).click()
  await expect(page).toHaveURL(/\/apps\/letters\/\d+$/)
}

const FIRST_MOMENT = 600

const lookAt = async (page: Page): Promise<void> => {
  await expect(page.getByRole('button', { name: /^(Save|Send)$/ })).toBeVisible()
  await page.waitForTimeout(FIRST_MOMENT)
}

async function chooseDay(page: Page): Promise<void> {
  await lookAt(page)
  const day = page.getByLabel('Day', { exact: true })
  await day.fill('1/14/2027')
  await day.press('Tab')
  await expect(day).toHaveValue('01/14/2027')
}

for (const viewport of WIDTHS) {
  const { width } = viewport
  test.describe(`at ${width}`, () => {
    test.use({ viewport })

    test(`an event begins out of a letter, filled and stored only by saving, at ${width}`, async ({ page }, info) => {
      const failures = faultsOf(page)
      const subject = `Offer ${width}`
      await writeLetter(page, subject)
      const letter = new URL(page.url()).pathname
      await picture(page, info, 'letter', width)
      const sent = sentBy(page)
      await page.getByRole('button', { name: 'Create event' }).first().click()

      await expect(page.getByLabel('Title')).toHaveValue(subject)
      await expect(page.getByLabel('People')).toHaveValue('lena@example.com')
      await expect(page.getByLabel('Description')).toHaveValue('Shall we meet about the offer?')
      await expect(page.getByText('Planner · From Letters')).toBeVisible()
      expect(page.url()).toMatch(/\/apps\/planner\/new\?view=form$/)
      expect(await page.evaluate(() => JSON.stringify(history.state))).not.toContain('Shall we meet')
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
      expect(sent).toEqual([])
      await picture(page, info, 'form', width)

      await page.getByRole('button', { name: 'Back to Letters' }).click()
      await expect(page).toHaveURL(new RegExp(`${letter}$`))
      expect(sent).toEqual([])
      await page.getByRole('button', { name: 'Create event' }).first().click()
      await chooseDay(page)
      await page.getByRole('button', { name: 'Save', exact: true }).click()
      await expect(page).toHaveURL(/\/apps\/planner\/\d+$/)
      expect(sent).toEqual(['POST /apps/planner'])
      await expect(page.getByText('Planner · From Letters')).toBeHidden()
      await picture(page, info, 'saved', width)
      await page.getByRole('link', { name: subject }).click()
      await expect(page).toHaveURL(new RegExp(`${letter}$`))
      expect(failures).toEqual([])
    })

    test(`words that are not saved stay, the form opens in a tab of its own, at ${width}`, async ({ page, context }, info) => {
      await writeLetter(page, `Plan ${width}`)
      await page.getByLabel('Note').fill('not saved yet')
      const [tab] = await Promise.all([context.waitForEvent('page'), page.getByRole('button', { name: 'Create event' }).first().click()])

      await expect(tab.getByLabel('Title')).toHaveValue(`Plan ${width}`)
      expect(await tab.evaluate(() => window.opener)).toBeNull()
      await picture(tab, info, 'tab', width)
      const closed = tab.waitForEvent('close')
      await Promise.allSettled([tab.getByRole('button', { name: 'Back to Letters' }).click()])
      await closed
      await expect(page.getByLabel('Note')).toHaveValue('not saved yet')
    })

    test(`a file of Files is linked or sent as a copy, only when saved, at ${width}`, async ({ page }, info) => {
      const name = `offer-${width}.txt`
      await putFile(page, await rootFolderId(page), name, 'the offer')
      const begin = async (entry: string) => {
        await page.goto('/files')
        await row(page, new RegExp(name)).click({ button: 'right' })
        await expect(page.getByRole('menuitem', { name: entry })).toBeVisible()
        await picture(page, info, 'files', width)
        await page.getByRole('menuitem', { name: entry }).click()
      }
      const given = async () => {
        await page.goto('/account/app-files')
        await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
        return page.getByText(name).count()
      }

      await begin('Create event')
      await expect(page.getByText('Planner can open this file when you send or save.')).toBeVisible()
      await picture(page, info, 'linked', width)
      expect(await given()).toBe(0)

      await begin('Create event')
      await chooseDay(page)
      await page.getByRole('button', { name: 'Save', exact: true }).click()
      await expect(page.getByText(`File: ${name}`)).toBeVisible()
      expect(await given()).toBe(1)
      await picture(page, info, 'given', width)

      await begin('Send by letter')
      await expect(page.getByText('Letters gets a copy when you send or save.')).toBeVisible()
      await picture(page, info, 'copied', width)
      await lookAt(page)
      await page.getByLabel('To', { exact: true }).fill('lena@example.com')
      await page.getByRole('button', { name: 'Send', exact: true }).click()
      await expect(page).toHaveURL(/\/apps\/letters\/\d+$/)
      await expect(page.getByRole('link', { name })).toBeVisible()
      expect(await given()).toBe(1)
    })
  })
}

const eventsOf = async (page: Page): Promise<number> => {
  await page.goto('/apps/planner')
  await expect(page.getByRole('heading', { name: 'Events' })).toBeVisible()
  return page.getByRole('link', { name: 'Hasty' }).count()
}

test('an app cannot store by itself, not from another page of its own and not behind a plain link', async ({ page }, info) => {
  const before = await eventsOf(page)
  await writeLetter(page, 'Haste')
  const letter = page.url()
  const sent = sentBy(page)
  const ways = [
    async () => {
      await page.getByRole('button', { name: 'More', exact: true }).click()
      await page.getByRole('menuitem', { name: 'Create task' }).click()
    },
    () => page.getByRole('link', { name: 'Plan quickly' }).click(),
  ]
  for (const way of ways) {
    await page.goto(letter)
    await way()
    await expect(page.getByText('Nothing was stored')).toBeVisible()
    await expect(page.getByText('Planner · From Letters')).toBeVisible()
    expect(sent).toEqual([])
  }
  await picture(page, info, 'hasty', 1440)
  expect(await eventsOf(page)).toBe(before)

  await page.goto(letter)
  await page.getByRole('link', { name: 'Plan quickly' }).click()
  await expect(page.getByText('Nothing was stored')).toBeVisible()
  await lookAt(page)
  await page.getByRole('button', { name: 'Save', exact: true }).click()
  await expect(page).toHaveURL(/\/apps\/planner\/\d+$/)
})

test('a link in a file, with the whole address of this cloud, is held like one of an app', async ({ page, baseURL }) => {
  const name = 'links.md'
  await putFile(page, await rootFolderId(page), name, `[Plan it](${baseURL}/apps/planner/hasty?day=1)`)
  await page.goto('/files')
  await row(page, new RegExp(name)).dblclick()
  const sent = sentBy(page)
  await page.getByRole('link', { name: 'Plan it' }).click()
  await expect(page.getByText('Nothing was stored')).toBeVisible()
  await expect(page.getByText('Planner · From Files')).toBeVisible()
  expect(sent).toEqual([])
})

test('an untouched form stays filled on its own path, and its value does not get into the address', async ({ page }) => {
  await writeLetter(page, 'Told to nobody')
  const sent = sentBy(page)
  await page.getByRole('button', { name: 'Create event' }).first().click()
  await expect(page.getByLabel('Title')).toHaveValue('Told to nobody')
  await lookAt(page)
  const staying = page.waitForRequest((request) => new URL(request.url()).pathname === '/apps/planner/new')
  await page.getByRole('link', { name: 'Look for this title' }).click()
  expect((await staying).url()).toMatch(/\/apps\/planner\/new$/)
  await expect(page).toHaveURL(/\/apps\/planner\/new$/)
  await expect(page.getByLabel('Title')).toHaveValue('Told to nobody')
  await expect(page.getByText('Planner · From Letters')).toBeVisible()
  expect(sent).toEqual([])
})

test('the line that says where a form comes from stays when the end of the page is brought into sight', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 520 })
  await writeLetter(page, 'Long way down')
  await page.getByRole('button', { name: 'Create event' }).first().click()
  await lookAt(page)
  const end = page.getByRole('link', { name: 'Leave for the list' })
  await expect(end).not.toBeInViewport()
  await end.evaluate((node) => node.scrollIntoView({ block: 'nearest' }))
  await expect(end).toBeInViewport()
  await expect(page.getByText('Planner · From Letters')).toBeInViewport()
})

test('an untouched form ends when the person goes to another page of the app, and Back does not bring it back', async ({ page }) => {
  await writeLetter(page, 'Leaving at once')
  const sent = sentBy(page)
  await page.getByRole('button', { name: 'Create event' }).first().click()
  await expect(page.getByLabel('Title')).toHaveValue('Leaving at once')
  await lookAt(page)
  const opening = page.waitForRequest((request) => new URL(request.url()).pathname === '/apps/planner')
  await page.getByRole('link', { name: 'Leave for the list' }).click()
  const asked = await opening
  expect(asked.headers()).not.toHaveProperty('x-begun')
  expect(asked.url()).toMatch(/\/apps\/planner$/)
  await expect(page.getByRole('heading', { name: 'Events' })).toBeVisible()
  await expect(page.getByText('Planner · From Letters')).toBeHidden()

  await page.goBack()
  await expect(page.getByRole('button', { name: 'Save', exact: true })).toBeVisible()
  await expect(page.getByLabel('Title')).toHaveValue('')
  await expect(page.getByText('Planner · From Letters')).toBeHidden()
  expect(sent).toEqual([])
})

test('a page that writes while its form is only begun fails with an ordinary error', async ({ page }) => {
  await writeLetter(page, 'Tidy')
  const warned: string[] = []
  page.on('console', (message) => void (message.type() === 'warning' && warned.push(message.text())))
  await page.getByRole('button', { name: 'More', exact: true }).click()
  await page.getByRole('menuitem', { name: 'New page' }).click()
  await expect(page.getByText('Something went wrong')).toBeVisible()
  await expect(page.getByText('You do not have permission')).toBeHidden()
  expect(warned.some((text) => text.includes('plugin planner: GET /tidy failed.'))).toBe(true)

  await page.goto('/apps/planner/tidy')
  await expect(page.getByRole('heading', { name: 'Tidied' })).toBeVisible()
  await page.goto('/apps/letters')
  await page.getByRole('link', { name: 'Tidy' }).first().click()
  await page.getByRole('link', { name: 'Tidy up' }).click()
  await expect(page.getByRole('heading', { name: 'Tidied' })).toBeVisible()
  await expect(page.getByText('Planner · From Letters')).toBeHidden()
})

test('a save that fails takes the file back', async ({ page }) => {
  const name = 'taken-back.txt'
  await putFile(page, await rootFolderId(page), name, 'the offer')
  await page.goto('/files')
  await row(page, new RegExp(name)).click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Create event' }).click()
  await expect(page.getByText('Planner can open this file when you send or save.')).toBeVisible()
  const back = page.waitForResponse((answer) => answer.url().endsWith('/begun/back'))
  await lookAt(page)
  await page.getByRole('button', { name: 'Save', exact: true }).click()
  expect((await back).status()).toBeLessThan(400)
  await expect(page.getByText('an event needs a day')).toBeVisible()
  await page.goto('/account/app-files')
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  await expect(page.getByText(name)).toHaveCount(0)
})

test('an app that is switched off leaves no trace', async ({ page }, info) => {
  await writeLetter(page, 'Alone')
  const letter = page.url()
  await expect(page.getByRole('button', { name: 'Create event' })).toHaveCount(1)
  const off = await page.request.put('/admin/apps/planner/enabled', { data: { enabled: false }, headers: { 'X-XSRF-TOKEN': await xsrf(page), Accept: 'application/json' }, maxRedirects: 0 })
  expect(off.status()).toBeLessThan(400)

  await page.goto(letter)
  await expect(page.getByRole('button', { name: 'Attach from Files' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Create event' })).toHaveCount(0)
  await page.getByRole('button', { name: 'More', exact: true }).click()
  await expect(page.getByRole('menuitem')).toHaveCount(1)
  await picture(page, info, 'without', 1440)
})
