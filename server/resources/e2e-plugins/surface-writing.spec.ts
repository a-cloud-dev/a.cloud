import { expect, test, type FrameLocator, type Locator, type Page } from '@playwright/test'
import { enter, requestLog } from './shell.ts'

const WORDS = 'the crane is booked for monday and the pier stays open until the tide turns'
const RUNS = 10

test.beforeEach(({ page }) => enter(page))

const update = (page: Page) => page.request.post('/__mock/plugins/update')
const frame = (page: Page, name: string): FrameLocator => page.frameLocator(`iframe[title="${name}"]`)
const editions = async (page: Page) => new Set((await requestLog(page)).filter((line) => line.includes('/easel/bundle/'))).size

async function openLetter(page: Page): Promise<Locator> {
  await page.goto('/apps/easel/year/2026')
  const letter = frame(page, 'Letter').getByRole('textbox', { name: 'Letter' })
  await letter.click()
  return letter
}

async function typeThrough(page: Page, updates: readonly number[]) {
  const sent: Promise<unknown>[] = []
  const started = Date.now()
  const due = [...updates]
  for (const letter of WORDS) {
    await page.keyboard.type(letter, { delay: 45 })
    if (due[0] !== undefined && Date.now() - started > due[0]) {
      due.shift()
      sent.push(update(page))
    }
  }
  await Promise.all(sent)
  expect(due).toEqual([])
}

for (let run = 1; run <= RUNS; run += 1) {
  test(`no letter is lost when an update comes while somebody types in a surface, run ${run}`, async ({ page }) => {
    const letter = await openLetter(page)
    await typeThrough(page, [600 + run * 60])

    await expect(letter).toHaveText(WORDS)
    expect(await editions(page)).toBe(1)

    await page.getByRole('banner').getByRole('button', { name: 'Show the tides' }).click()
    await expect.poll(() => editions(page)).toBe(2)
  })
}

test('two updates two seconds apart lose no letter either', async ({ page }) => {
  const letter = await openLetter(page)
  await typeThrough(page, [500, 2500])

  await expect(letter).toHaveText(WORDS)
  await expect(page.getByText('This app page stopped')).toHaveCount(0)
})

for (const [name, role] of [
  ['Cells', 'grid'],
  ['Own', 'textbox'],
] as const) {
  test(`an update waits for whoever writes in an editor of its own kind: ${name}`, async ({ page }) => {
    await page.goto('/apps/easel/sheet')
    const place = frame(page, 'Sheet').getByRole(role, { name })
    await place.click()
    await page.keyboard.type('pier', { delay: 40 })
    await update(page)
    await page.waitForTimeout(700)
    await page.keyboard.type(' four', { delay: 40 })
    await expect(place).toHaveText('pier four')
    expect(await editions(page)).toBe(1)

    await frame(page, 'Sheet').getByRole('button', { name: 'Press' }).click()
    await expect.poll(() => editions(page)).toBe(2)
  })
}

test('somebody who only looks, presses keys that write nothing or presses a button holds nothing back', async ({ page }) => {
  await page.goto('/apps/easel/sheet')
  await frame(page, 'Sheet').getByRole('grid', { name: 'Cells' }).click()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Shift')
  await frame(page, 'Sheet').getByRole('button', { name: 'Press' }).press('Enter')

  await update(page)

  await expect.poll(() => editions(page)).toBe(2)
})

test('a composition holds the update back from its first letter', async ({ page, browserName }) => {
  test.skip(browserName !== 'chromium', 'only Chromium lets a test compose')
  await page.goto('/apps/easel/sheet')
  const own = frame(page, 'Sheet').getByRole('textbox', { name: 'Own' })
  await own.click()
  const keyboard = await page.context().newCDPSession(page)
  await keyboard.send('Input.imeSetComposition', { text: 'に', selectionStart: 1, selectionEnd: 1 })

  await update(page)
  await page.waitForTimeout(700)

  expect(await editions(page)).toBe(1)
})
