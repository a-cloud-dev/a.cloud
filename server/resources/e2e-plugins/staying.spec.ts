import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const NOTE = 'Spring tide at noon'

const letter = (page: Page) => page.frameLocator('iframe[title="Letter"]').getByRole('textbox', { name: 'Letter' })
const side = (page: Page) => page.getByRole('complementary', { name: 'Side bar' })

let started: string[] = []

const expectSameSurface = async (page: Page) => {
  await expect(letter(page)).toHaveText(NOTE)
  expect(started).toHaveLength(1)
}

test.beforeEach(async ({ page }) => {
  await enter(page)
  started = []
  page.on('request', (request) => {
    if (request.url().includes('/plugin-surface/')) started = [...started, request.url()]
  })
  await page.goto('/apps/easel/year/2026')
  await letter(page).click()
  await page.keyboard.insertText(NOTE)
  await expectSameSurface(page)
})

test('an entry that acts goes to another address and the surface stays', async ({ page }) => {
  await side(page).getByRole('link', { name: '2027' }).click()
  await expect(page).toHaveURL('/apps/easel/year/2027')
  await expect(page).toHaveTitle(/Tides of 2027/)
  await expect(side(page).getByRole('link', { name: '2027' })).toHaveAttribute('aria-current', 'page')
  await expectSameSurface(page)
})

test('an entry shows whether it is on, by pointer and by keyboard, and the surface stays', async ({ page }) => {
  const tides = side(page).getByRole('button', { name: 'Tides', exact: true })
  await expect(tides).toHaveAttribute('aria-pressed', 'true')
  await tides.click()
  await expect(tides).toHaveAttribute('aria-pressed', 'false')
  await tides.press('Enter')
  await expect(tides).toHaveAttribute('aria-pressed', 'true')
  await expect(page).toHaveURL('/apps/easel/year/2026')
  await expectSameSurface(page)
})

test('the gear opens a dialog over the page and the surface stays', async ({ page }) => {
  await page.getByRole('button', { name: 'Easel settings' }).click()
  const dialog = page.getByRole('dialog', { name: 'Settings of the tides' })
  await expect(dialog.getByText('Tides are shown')).toBeVisible()
  await expect(page).toHaveURL('/apps/easel/year/2026')
  await page.keyboard.press('Escape')
  await expect(dialog).toHaveCount(0)
  await expectSameSurface(page)
})

for (const width of [1440, 375]) {
  test(`at ${width} px the surface has the whole room below the bar beside a Spacer in the header`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 })
    await expect(page.getByRole('banner').getByRole('button', { name: 'Show the tides' })).toBeVisible()
    const bar = await page.getByRole('banner').boundingBox()
    const surface = await page.locator('iframe[title="Letter"]').boundingBox()
    const below = (bar?.y ?? 0) + (bar?.height ?? 0)
    expect(surface?.y).toBeCloseTo(below, 0)
    expect(surface?.height).toBeGreaterThan((800 - below) * 0.9)
  })
}
