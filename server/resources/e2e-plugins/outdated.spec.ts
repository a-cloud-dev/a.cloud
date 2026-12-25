import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const open = async (page: Page, username: string) => {
  await enter(page, username)
  await page.goto('/apps/easel/outdated')
  const told = page.getByRole('main').getByRole('status')
  await expect(told).toContainText('Easel needs an update')
  await expect(told).toContainText('Its data is kept.')
  await expect(page.getByText(/try again/i)).toHaveCount(0)
  for (const [colorScheme, width] of [
    ['light', 1440],
    ['dark', 375],
  ] as const) {
    await page.emulateMedia({ colorScheme })
    await page.setViewportSize({ width, height: 800 })
    await expect(told).toBeInViewport({ ratio: 1 })
    const bar = page.getByRole('banner')
    await expect(bar.getByRole(width === 375 ? 'img' : 'link', { name: 'Easel', exact: true })).toBeVisible()
    await expect(bar.getByText('Today')).toHaveCount(0)
    await expect(page.getByRole('complementary', { name: 'Side bar' })).toHaveCount(0)
    await page.screenshot({ path: test.info().outputPath(`outdated-${username}-${colorScheme}-${width}.png`) })
  }
  return told
}

test('an administrator gets from an outdated app to it in the App Store', async ({ page }) => {
  const told = await open(page, 'anna')
  await expect(told.getByRole('link', { name: 'Open in the App Store' })).toHaveAttribute('href', '/admin/apps/easel')
})

test('everybody else is sent to their administrator', async ({ page }) => {
  const told = await open(page, 'ben')
  await expect(told).toContainText('Ask your administrator.')
  await expect(told.getByRole('link')).toHaveCount(0)
})
