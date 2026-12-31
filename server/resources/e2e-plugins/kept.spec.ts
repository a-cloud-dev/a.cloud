import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

test.beforeEach(async ({ page }) => {
  await enter(page)
})

const seconds = async (page: Page): Promise<number> => Number((await page.getByText(/^Steeping for \d+ s$/).textContent())?.replace(/\D/g, ''))

async function start(page: Page): Promise<void> {
  await page.goto('/apps/easel/timer')
  await page.getByRole('button', { name: 'Start the tea timer' }).click()
  await page.frameLocator('iframe[title="Notes on the tea"]').getByRole('textbox', { name: 'Body' }).fill('Earl Grey, four minutes')
}

async function toHome(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Apps', exact: true }).click()
  await page.locator('a[href="/home"]').first().click()
  await expect(page).toHaveURL(/\/home/)
}

test('a kept window runs on while the person is in another app, and leads back', async ({ page }, info) => {
  const shot = (name: string) => page.screenshot({ path: `test-results/kept-${name}-${info.project.name}.png` })
  await start(page)
  await shot('app')
  await toHome(page)
  const pill = page.getByRole('group', { name: 'Tea timer' })
  await expect(pill).toBeVisible()
  await expect(page.getByRole('dialog', { name: 'Tea timer' })).toBeHidden()
  const before = await seconds(page).catch(() => -1)
  await shot('home')
  await page.emulateMedia({ colorScheme: 'dark' })
  await shot('home-dark')
  await page.setViewportSize({ width: 375, height: 740 })
  await shot('home-phone-dark')
  await page.emulateMedia({ colorScheme: 'light' })
  await shot('home-phone')
  await page.setViewportSize({ width: 1440, height: 900 })
  await expect.poll(() => seconds(page)).toBeGreaterThanOrEqual(Math.max(before, 0) + 2)

  await pill.getByRole('button', { name: 'Back to Tea timer' }).click()
  await expect(page).toHaveURL(/\/apps\/easel\/timer/)
  await expect(pill).toBeHidden()
  await expect(page.frameLocator('iframe[title="Notes on the tea"]').getByRole('textbox', { name: 'Body' })).toContainText('Earl Grey, four minutes')
  expect(await seconds(page)).toBeGreaterThanOrEqual(Math.max(before, 0) + 2)
})

test('the pill ends a kept window for good', async ({ page }) => {
  await start(page)
  await toHome(page)
  await page.getByRole('button', { name: 'End Tea timer' }).click()
  await expect(page.getByRole('group', { name: 'Tea timer' })).toBeHidden()
  await expect(page.locator('iframe[title="Notes on the tea"]')).toHaveCount(0)
})
