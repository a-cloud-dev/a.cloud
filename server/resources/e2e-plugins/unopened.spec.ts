import { expect, test } from '@playwright/test'
import { enter } from './shell.ts'

const LINK = '/apps/easel/open/7?at=%5B%22body%22%2C3%5D'

test('a link to a file never opened with the app asks, opens as asked, and back leads to where one came from', async ({ page }) => {
  await enter(page)
  await page.goto('/account')
  await page.goto(LINK)
  const main = page.getByRole('main')
  await expect(main.getByRole('heading', { name: 'Open Quartalsbericht 2027.docx with Easel' })).toBeVisible()
  await expect(page.getByRole('complementary', { name: 'Side bar' })).toHaveCount(0)
  await expect(main.getByRole('button', { name: 'Open', exact: true })).not.toBeFocused()

  await main.getByRole('button', { name: 'Open', exact: true }).click()
  await expect(main.getByRole('heading', { name: 'Open Quartalsbericht 2027.docx with Easel' })).toHaveCount(0)
  expect(new URL(page.url()).pathname + new URL(page.url()).search).toBe(LINK)

  await page.goBack()
  await expect(page).toHaveURL(/\/account$/)
})

for (const [locale, button] of [
  ['en', 'Open'],
  ['de', 'Öffnen'],
] as const) {
  test(`the question fits light, dark and phone: ${locale}`, async ({ page, baseURL }) => {
    await enter(page)
    await page.context().addCookies([{ name: 'acloud.locale', value: locale, url: baseURL ?? '' }])
    await page.evaluate((chosen) => localStorage.setItem('acloud.locale', chosen), locale)
    await page.goto(LINK)
    const open = page.getByRole('main').getByRole('button', { name: button, exact: true })
    await expect(open).toBeEnabled()
    for (const [colorScheme, width] of [
      ['light', 1440],
      ['dark', 1440],
      ['light', 375],
      ['dark', 375],
    ] as const) {
      await page.emulateMedia({ colorScheme })
      await page.setViewportSize({ width, height: 800 })
      await expect(open).toBeInViewport({ ratio: 1 })
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
      await page.screenshot({ path: test.info().outputPath(`unopened-${locale}-${colorScheme}-${width}.png`) })
    }
  })
}
