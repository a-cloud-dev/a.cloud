import { expect, test } from '@playwright/test'
import { signIn } from './helpers'

test('the app launcher and mobile navigation load branded app marks', async ({ page }) => {
  await signIn(page)
  await page.getByRole('button', { name: 'Apps', exact: true }).click()
  const launcher = page.getByRole('list', { name: 'Apps' })
  for (const app of ['Files', 'Calendar', 'App Store']) {
    const image = launcher.getByRole('link', { name: app, exact: true }).locator('img')
    await expect(image).toBeVisible()
    await expect(image).toHaveAttribute('alt', '')
    await expect.poll(() => image.evaluate(node => node instanceof HTMLImageElement && node.naturalWidth > 0)).toBe(true)
  }

  await page.keyboard.press('Escape')
  await page.keyboard.press('Control+k')
  const palette = page.getByRole('dialog')
  await expect(palette.getByRole('option', { name: 'Files', exact: true }).locator('img[width="16"]')).toBeVisible()
  await page.keyboard.press('Escape')

  await page.setViewportSize({ width: 390, height: 844 })
  const bottomImage = page.getByRole('link', { name: 'Files', exact: true }).locator('img[width="20"]')
  await expect(bottomImage).toBeVisible()
  await expect.poll(() => bottomImage.evaluate(node => node instanceof HTMLImageElement && node.naturalWidth > 0)).toBe(true)
})
