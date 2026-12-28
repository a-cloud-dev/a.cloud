import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const ships = (page: Page) => page.getByRole('list', { name: 'Ships' }).getByRole('listitem')
const button = (page: Page, name: string) => page.getByRole('button', { name })

for (const width of [1200, 375])
  test(`the pages of a list are turned below it, on ${width} pixels`, async ({ page }) => {
    await page.setViewportSize({ width, height: 740 })
    await enter(page)
    await page.goto('/apps/easel/leafed')
    await expect(ships(page)).toHaveCount(20)
    await expect(page.getByText('1–20 of 45')).toBeVisible()
    await expect(button(page, 'Previous page')).toBeDisabled()

    await button(page, 'Next page').click()
    await expect(page.getByText('21–40 of 45')).toBeVisible()
    await expect(ships(page).first()).toContainText('Ship 21')

    await button(page, 'Next page').click()
    await expect(page.getByText('41–45 of 45')).toBeVisible()
    await expect(ships(page)).toHaveCount(5)
    await expect(button(page, 'Next page')).toBeDisabled()

    await button(page, 'Previous page').click()
    await expect(ships(page).first()).toContainText('Ship 21')
  })

test('rows chosen on one page stay chosen on the next', async ({ page }) => {
  await enter(page)
  await page.goto('/apps/easel/leafed?moved')
  await page.getByRole('checkbox', { name: 'Ship 3', exact: false }).first().click()
  await expect(page.getByText('Chosen: 1')).toBeVisible()
  await button(page, 'Next page').click()
  await expect(ships(page).first()).toContainText('Ship 21')
  await expect(page.getByText('Chosen: 1')).toBeVisible()
  await button(page, 'Previous page').click()
  await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(1)
})
