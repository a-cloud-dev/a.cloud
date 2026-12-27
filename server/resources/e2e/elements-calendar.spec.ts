import { mkdirSync } from 'node:fs'
import { resolve } from 'node:path'
import { expect, test, type Locator } from '@playwright/test'
import { box, open, SHOTS } from './support/elements'
import { GALLERY } from './support/gallery'

const WIDTHS = [375, 1440]
const NEAR = 3
const ROOM = 20
const THEMES = ['light', 'dark']

test.use({ baseURL: GALLERY })

test.beforeAll(() => {
  mkdirSync(SHOTS, { recursive: true })
})

test('people side by side scroll sideways on a phone and keep the hours in sight', async ({ page }) => {
  await open(page, 'beside', 375)
  const head = page.getByRole('columnheader', { name: 'Ines Prado' })
  await expect(head).not.toBeInViewport()
  await head.evaluate((element) => element.scrollIntoView({ inline: 'end' }))
  await expect(head).toBeInViewport()
  expect((await box(page.getByText('10 AM'))).x).toBeGreaterThanOrEqual(0)
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375)
})

for (const width of WIDTHS)
  test(`a whole year fits the width of ${width} px`, async ({ page }) => {
    await open(page, 'year', width)
    await page.screenshot({ path: resolve(SHOTS, `year-${width}.png`) })
    const months = await page.locator('[data-month]').evaluateAll((found) => found.map((month) => month.getBoundingClientRect().right))
    expect(months).toHaveLength(12)
    expect(Math.max(...months)).toBeLessThanOrEqual(width)
  })

for (const theme of THEMES)
  test(`only the sheet goes to paper, dark on white, ${theme}`, async ({ page }) => {
    await page.addInitScript(() => Object.assign(window, { print: () => undefined }))
    await open(page, 'paper', 1440, theme)
    const sheet = page.locator('[data-slot="print"]')
    await expect(sheet).toBeAttached()
    await expect(sheet).toBeHidden()
    await page.emulateMedia({ media: 'print' })
    await expect(sheet).toBeVisible()
    await expect(page.locator('[data-occ]').first()).toBeHidden()
    await page.screenshot({ path: resolve(SHOTS, `paper-${theme}.png`), fullPage: true })
    expect(await sheet.evaluate((element) => getComputedStyle(element).backgroundColor)).toBe('rgb(255, 255, 255)')
  })

for (const width of WIDTHS)
  test(`the day of a list stands beside its first entry and stays while its entries go by at ${width} px`, async ({ page }) => {
    await open(page, 'long-days', width)
    const list = page.getByRole('list', { name: 'List of entries' })
    const days = page.locator('[data-slot="list-day"]')
    const number = days.first().locator('span').first()
    const middle = async (found: Locator) => {
      const { y, height } = await box(found)
      return y + height / 2
    }
    expect(Math.abs((await middle(number)) - (await middle(page.getByText('Ferry 1', { exact: true }).first())))).toBeLessThanOrEqual(NEAR)
    const scrollTo = (top: number) => list.evaluate((element, to) => element.scrollTo(0, to), top)
    await scrollTo(300)
    await expect(page.getByText('Ferry 1', { exact: true }).first()).not.toBeInViewport()
    await expect(number).toBeInViewport({ ratio: 1 })
    const third = await days.nth(2).evaluate((element) => element.getBoundingClientRect().top)
    await scrollTo(third + 300)
    await page.screenshot({ path: resolve(SHOTS, `long-days-${width}.png`) })
    const month = await box(page.getByText('February 2027').last())
    const shown = await box(days.nth(2))
    expect(shown.y).toBeGreaterThanOrEqual(month.y + month.height)
    expect(shown.y).toBeLessThan(month.y + month.height + ROOM)
  })
