import { expect, test, type Page } from '@playwright/test'
import { painted, timePasses } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'

test.use({ viewport: { width: 1280, height: 420 } })
test.beforeEach(async ({ page }) => {
  await page.clock.install()
  await enter(page)
})

const A_MOMENT_MS = 1000

async function placeIsKept(page: Page): Promise<void> {
  await timePasses(page, A_MOMENT_MS)
  await painted(page)
}

const develop = (page: Page) => page.request.post('/__mock/plugins/update?development')

const scrolled = (): number => Math.max(...[document.scrollingElement, ...document.querySelectorAll('*')].map((element) => element?.scrollTop ?? 0))

test('a page in development stands where it was, with the half-typed text, after each edition', async ({ page }) => {
  await develop(page)
  await page.goto('/apps/notes')
  const title = page.getByRole('textbox', { name: 'Title' })
  for (const note of Array.from({ length: 20 }, (_, at) => `Note ${at}`)) {
    await title.fill(note)
    await page.getByRole('button', { name: 'Add' }).click()
    await expect(page.getByText(note, { exact: true })).toBeVisible()
    await expect(title).toHaveValue('')
  }
  await title.fill('half a sentence')
  await page.getByText('Note 10', { exact: true }).hover()
  const before = await page.evaluate(scrolled)
  expect(before).toBeGreaterThan(0)

  for (const _ of [1, 2]) {
    const old = await title.elementHandle()
    await develop(page)
    await expect.poll(() => old?.evaluate((element) => element.isConnected)).toBe(false)

    await expect(title).toHaveValue('half a sentence')
    await expect.poll(() => page.evaluate(scrolled)).toBe(before)
  }
  await page.getByRole('button', { name: 'Add' }).click()
  await expect(page.getByText('half a sentence', { exact: true })).toBeVisible()
})

test('a surface in development stands where it was after an edition', async ({ page }) => {
  await develop(page)
  await page.goto('/apps/easel/year/2026')
  const frame = page.locator('iframe[title="Letter"]')
  const letter = frame.contentFrame().getByRole('textbox', { name: 'Letter' })
  const place = () => letter.evaluate(() => document.scrollingElement?.scrollTop)
  await letter.evaluate(() => document.scrollingElement?.scrollTo(0, 130))
  await expect.poll(place).toBe(130)
  await placeIsKept(page)
  const old = await frame.elementHandle()

  await develop(page)
  await expect.poll(() => old?.evaluate((element) => element.isConnected)).toBe(false)

  await expect.poll(place).toBe(130)
})

test('a surface opened again without an edition starts at its beginning', async ({ page }) => {
  await develop(page)
  await page.goto('/apps/easel/year/2026')
  const letter = page.frameLocator('iframe[title="Letter"]').getByRole('textbox', { name: 'Letter' })
  const place = () => letter.evaluate(() => document.scrollingElement?.scrollTop)
  await letter.evaluate(() => document.scrollingElement?.scrollTo(0, 130))
  await expect.poll(place).toBe(130)
  await placeIsKept(page)

  await page.getByRole('button', { name: 'Apps', exact: true }).click()
  await page.locator('a[href="/home"]').first().click()
  await expect(page).toHaveURL(/\/home/)
  await expect(letter).toHaveCount(0)
  await page.goBack()

  await expect(letter).toBeVisible()
  await timePasses(page, A_MOMENT_MS)
  expect(await place()).toBe(0)
})
