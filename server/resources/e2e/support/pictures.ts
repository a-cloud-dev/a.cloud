import { expect, type Page } from '@playwright/test'

const SHOTS = process.env.SHOTS
const SIZES = [
  { width: 1280, height: 900 },
  { width: 375, height: 812 },
]

export async function speakGerman(page: Page, address: string): Promise<void> {
  await page.context().addCookies([{ name: 'acloud.locale', value: 'de', url: address }])
}

export async function shoot(page: Page, name: string): Promise<void> {
  for (const size of SIZES) {
    await page.setViewportSize(size)
    await expect(page.locator('body')).toHaveJSProperty('scrollWidth', size.width)
    if (!SHOTS) continue
    for (const colorScheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme })
      await page.screenshot({ path: `${SHOTS}/${name}-${size.width}-${colorScheme}.png`, animations: 'disabled' })
    }
  }
  await page.emulateMedia({ colorScheme: 'light' })
  await page.setViewportSize({ width: 1280, height: 900 })
}
