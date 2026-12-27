import { mkdirSync } from 'node:fs'
import { resolve } from 'node:path'
import { expect, test } from '@playwright/test'
import { box, open, SHOTS } from './support/elements'
import { GALLERY } from './support/gallery'

const WIDTHS = [375, 1440]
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
