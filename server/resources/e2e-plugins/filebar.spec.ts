import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

test.beforeEach(({ page }) => enter(page))

const LETTER = '/apps/easel/letter'
const bar = (page: Page) => page.getByRole('banner')
const letter = (page: Page) => page.frameLocator('iframe[title="Letter"]').getByRole('textbox', { name: 'Letter' })
const note = (page: Page) => page.frameLocator('iframe[title="Letter"]').getByRole('note')

test('an open file has one bar, and its state follows the typing', async ({ page }) => {
  await page.goto(LETTER)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Letter to Lea.docx')
  await expect(page.getByRole('banner')).toHaveCount(1)
  await expect(bar(page).getByRole('button', { name: 'Open the menu' })).toHaveCount(0)
  await expect(bar(page).getByRole('status')).toHaveText('Saved')
  await expect(bar(page).getByRole('button', { name: 'Undo' })).toBeDisabled()

  await letter(page).click()
  await page.keyboard.type('Dear Lea')
  await expect(bar(page).getByRole('button', { name: 'Undo' })).toBeEnabled()
  await expect(letter(page)).toBeFocused()
  await expect(bar(page).getByRole('status')).toHaveText('Saved')

  await bar(page).getByRole('button', { name: 'Undo' }).click()
  await expect(letter(page)).toHaveText('Dear Le')
  await expect(letter(page)).toBeFocused()
  await expect(bar(page).getByRole('button', { name: 'Redo' })).toBeEnabled()
})

test('a menu of the bar shows what is on and gives the keyboard back', async ({ page }) => {
  await page.goto(LETTER)
  await expect(letter(page)).toBeFocused()
  await bar(page).getByRole('button', { name: 'More for this letter' }).click()
  await page.getByRole('menuitemcheckbox', { name: 'Ruler', checked: false }).click()
  await expect(letter(page)).toBeFocused()
  await bar(page).getByRole('button', { name: 'More for this letter' }).click()
  await expect(page.getByRole('menuitemcheckbox', { name: 'Ruler', checked: true })).toBeVisible()
  await letter(page).click()
  await expect(page.getByRole('menu')).toHaveCount(0)
})

for (const by of ['mouse', 'keyboard'] as const) {
  test(`a style chosen in the ribbon by ${by} leaves the keyboard in the text`, async ({ page }) => {
    await page.goto('/apps/easel/styles')
    await expect(letter(page)).toBeFocused()
    const style = page.getByRole('button', { name: /^Style: / })
    const heading = page.getByRole('menuitemradio', { name: 'Heading' }).or(page.getByRole('menuitem', { name: 'Heading' }))
    if (by === 'mouse') {
      await style.click()
      await heading.click()
    } else {
      await style.press('Enter')
      await heading.press('Enter')
    }
    await expect(style).toHaveText('Heading')
    await expect(page.getByRole('menu')).toHaveCount(0)
    await expect(letter(page)).toBeFocused()
    await page.keyboard.type('Dear Lea')
    await expect(letter(page)).toHaveText('Dear Lea')
  })
}

const lateSurface = (page: Page) =>
  page.route('**/plugin-surface/**', async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 1500))
    await route.continue()
  })

test('a letter that loads late leaves an open menu open', async ({ page }) => {
  await lateSurface(page)
  await page.goto(LETTER)
  await bar(page).getByRole('button', { name: 'More for this letter' }).press('Enter')
  await expect(page.getByRole('menu')).toBeVisible()
  await expect(letter(page)).toBeVisible()
  await page.waitForTimeout(1000)
  await expect(page.getByRole('menu')).toBeVisible()
  await expect(letter(page)).not.toBeFocused()
})

test('a letter that loads late takes nothing from a name being typed', async ({ page }) => {
  await lateSurface(page)
  await page.goto(LETTER)
  await bar(page).getByRole('button', { name: 'Letter to Lea.docx' }).press('Enter')
  await page.keyboard.type('Harbour dues of the whole', { delay: 100 })
  await expect(letter(page)).toBeVisible()
  await page.keyboard.type(' year', { delay: 100 })
  await expect(bar(page).getByRole('textbox', { name: 'Name' })).toHaveValue(/Harbour dues of the whole year/)
})

test('the name is changed where it stands', async ({ page }) => {
  await page.goto(LETTER)
  await bar(page).getByRole('button', { name: 'Letter to Lea.docx' }).click()
  await bar(page).getByRole('textbox', { name: 'Name' }).fill('Note.docx')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Note.docx')
  await expect(page).toHaveTitle(/Note\.docx/)
})

const openSearch = async (page: Page) => {
  await bar(page).getByRole('button', { name: /Search in this letter/ }).click()
  await expect(page.getByRole('combobox')).toBeFocused()
}

test('the one search finds in the file and runs its commands', async ({ page }) => {
  await page.goto(LETTER)
  await openSearch(page)
  await page.keyboard.press('Escape')
  await expect(letter(page)).toBeFocused()
  await openSearch(page)
  await page.keyboard.type('date')
  await expect(page.getByRole('option').first()).toContainText('date')
  await page.getByRole('option', { name: /in this file/ }).click()
  await expect(note(page)).toHaveText('found date')

  await openSearch(page)
  await page.keyboard.type('insert')
  await page.getByRole('option', { name: /Insert the date/ }).click()
  await expect(letter(page)).toHaveText('24 December')
  await expect(letter(page)).toBeFocused()
})

test('a search opened again at once keeps what is typed, also when the answers arrive', async ({ page }) => {
  const faults: string[] = []
  page.on('pageerror', (fault) => faults.push(fault.message))
  await page.goto(LETTER)
  await expect(letter(page)).toBeFocused()
  await openSearch(page)
  await page.keyboard.press('Escape')
  await openSearch(page)
  const answered = page.waitForResponse(/\/search\?q=date/)
  await page.keyboard.type('date')
  await answered
  await page.waitForTimeout(1200)
  await expect(page.getByRole('combobox')).toBeFocused()
  await expect(page.getByRole('combobox')).toHaveValue('date')
  await expect(letter(page)).toHaveText('')
  expect(faults).toEqual([])
})

test('back waits until the work is saved, then the bar is that of a.cloud again', async ({ page }) => {
  await page.goto(LETTER)
  await letter(page).click()
  await page.keyboard.type('Dear Lea')
  await bar(page).getByRole('button', { name: 'All drawings' }).click()
  await expect(page).toHaveURL(LETTER)
  await expect(page).toHaveURL('/apps/easel')
  await expect(page.locator('[data-slot="file-bar"]')).toHaveCount(0)
  await expect(bar(page).getByRole('link', { name: 'Easel' })).toBeVisible()
})

for (const width of [320, 375, 768, 1024, 1440, 1920]) {
  test(`one row at ${width} px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 })
    await page.goto(LETTER)
    await expect(letter(page)).toBeVisible()
    const row = bar(page)
    const box = await row.boundingBox()
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width)
    const targets = await row.locator('button:visible, a:visible').evaluateAll((all) => all.map((one) => one.getBoundingClientRect()).map(({ left, right, top, bottom }) => ({ left, right, top, bottom })))
    for (const { left, right, top, bottom } of targets) {
      expect(Math.min(right - left, bottom - top)).toBeGreaterThanOrEqual(24)
      expect(left).toBeGreaterThanOrEqual(0)
      expect(right).toBeLessThanOrEqual(width)
      expect(bottom).toBeLessThanOrEqual((box?.y ?? 0) + (box?.height ?? 0))
    }
    const inOrder = [...targets].sort((one, other) => one.left - other.left)
    for (const [index, { right }] of inOrder.entries()) expect(right).toBeLessThanOrEqual((inOrder[index + 1]?.left ?? width) + 1)
  })
}

test('on a phone undo stays and everything else stands in one menu', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 800 })
  await page.goto(LETTER)
  await letter(page).click()
  await page.keyboard.type('Dear')
  await bar(page).getByRole('button', { name: 'Undo' }).click()
  await expect(letter(page)).toHaveText('Dea')
  await bar(page).getByRole('button', { name: 'More', exact: true }).click()
  await expect(page.getByRole('menuitem', { name: 'Redo' })).toBeVisible()
  await page.getByRole('menuitem', { name: /Notifications/ }).click()
  await expect(page.getByRole('heading', { name: 'Notifications' })).toBeVisible()
  await expect(page.getByRole('navigation', { name: 'Primary navigation' })).toHaveCount(0)
})

for (const width of [320, 375]) {
  test(`at ${width} px the main button stays beside a long name`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 })
    await page.goto(LETTER)
    await expect(letter(page)).toBeFocused()
    await bar(page).getByRole('button', { name: 'Letter to Lea.docx' }).click()
    await bar(page).getByRole('textbox', { name: 'Name' }).fill('A letter to Lea about the harbour, the tides and the boats of the summer.docx')
    await page.keyboard.press('Enter')
    for (const name of ['All drawings', 'Search in this letter and everywhere', 'Share', 'More']) await expect(bar(page).getByRole('button', { name, exact: true })).toBeInViewport({ ratio: 1 })
    await expect(bar(page).getByText('Share', { exact: true })).toHaveCount(0)
    const title = page.getByRole('heading', { level: 1 })
    expect(await title.evaluate((one) => one.clientWidth)).toBeGreaterThan(24)
    await bar(page).getByRole('button', { name: 'More', exact: true }).click()
    await expect(page.getByRole('menuitem', { name: 'Print' })).toBeVisible()
    await expect(page.getByRole('menuitem', { name: 'Share' })).toHaveCount(0)
  })

  for (const way of ['touch', 'keyboard'])
    test(`at ${width} px a menu inside More stays on the screen and leads back by ${way}`, async ({ page }) => {
      const choose = async (name: string, key: string) => {
        const entry = page.getByRole('menuitem', { name, exact: true })
        if (way === 'touch') return entry.click()
        await entry.focus()
        await page.keyboard.press(key)
      }
      await page.setViewportSize({ width, height: 800 })
      await page.goto(LETTER)
      await expect(letter(page)).toBeFocused()
      await bar(page).getByRole('button', { name: 'More', exact: true }).click()
      await choose('More for this letter', 'ArrowRight')
      const menu = page.getByRole('menu')
      await expect(menu).toHaveCount(1)
      await expect(menu).toBeInViewport({ ratio: 1 })
      for (const entry of [page.getByRole('menuitemcheckbox', { name: 'Ruler' }), page.getByRole('menuitem', { name: 'Clear the letter' })]) await expect(entry).toBeInViewport({ ratio: 1 })
      await expect(page.getByRole('menuitem', { name: 'More for this letter' })).toBeFocused()
      await choose('More for this letter', 'ArrowLeft')
      await expect(page.getByRole('menuitem', { name: 'Print' })).toBeVisible()
      await expect(page.getByRole('menuitem', { name: 'More for this letter' })).toBeFocused()
      await choose('More for this letter', 'Enter')
      await page.getByRole('menuitemcheckbox', { name: 'Ruler' }).click()
      await expect(menu).toHaveCount(0)
    })
}

test('a count stays inside the bar, and the main button has its word where there is room', async ({ page }) => {
  await page.goto(LETTER)
  await letter(page).click()
  await page.keyboard.insertText('x'.repeat(120))
  const count = bar(page).getByText('99+', { exact: true })
  const [badge, row] = [await count.boundingBox(), await bar(page).boundingBox()]
  expect((badge?.y ?? 0) - (row?.y ?? 0)).toBeGreaterThanOrEqual(4)
  await expect(bar(page).getByText('Share', { exact: true })).toBeVisible()
  await bar(page).getByRole('button', { name: 'Letter to Lea.docx' }).click()
  await bar(page).getByRole('textbox', { name: 'Name' }).fill('A letter to Lea about the harbour, the tides and the boats of the summer.docx')
  await page.keyboard.press('Enter')
  const word = bar(page).getByText('Share', { exact: true })
  for (let width = 1400; width > 800 && (await word.count()) > 0; width -= 20) {
    await page.setViewportSize({ width, height: 800 })
    await page.waitForTimeout(100)
  }
  await expect(word).toHaveCount(0)
  await expect(bar(page).getByRole('button', { name: 'Share' })).toBeVisible()
})

test('the bar and Files show a type of file with the same picture', async ({ page }) => {
  await page.goto(LETTER)
  await expect(bar(page).locator('[data-kind="doc"]')).toBeVisible()
  const drawn = await bar(page).locator('[data-kind="doc"] svg path').evaluateAll((paths) => paths.map((path) => path.getAttribute('d')))
  await page.goto('/files')
  await page.getByRole('button', { name: 'New', exact: true }).click()
  const entry = page.getByRole('menuitem', { name: 'Document', exact: true })
  expect(await entry.locator('[data-kind="doc"] svg path').evaluateAll((paths) => paths.map((path) => path.getAttribute('d')))).toEqual(drawn)
  await expect(page.getByRole('menuitem', { name: 'Spreadsheet' }).locator('[data-kind="sheet"]')).toBeVisible()
})
