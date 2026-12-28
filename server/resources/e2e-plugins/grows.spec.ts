import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const frame = (page: Page) => page.locator('iframe[title="Berths"]')
const highOf = async (page: Page) => (await frame(page).boundingBox())?.height
const inside = (page: Page) => frame(page).contentFrame()

for (const width of [1200, 375])
  test(`a surface is as high as what it draws, on ${width} pixels`, async ({ page }) => {
    await page.setViewportSize({ width, height: 740 })
    await enter(page)
    await page.goto('/apps/easel/grows')
    await expect(inside(page).getByText('Berth 3')).toBeVisible()
    await expect.poll(() => highOf(page)).toBe(3 * 30 + 60)

    await inside(page).getByRole('button', { name: 'One more' }).click()
    await expect.poll(() => highOf(page)).toBe(4 * 30 + 60)
    const [box, below] = [await frame(page).boundingBox(), await page.getByText('Below the berths').boundingBox()]
    expect(below?.y).toBeGreaterThanOrEqual((box?.y ?? 0) + (box?.height ?? 0))

    await page.getByRole('button', { name: 'One line' }).click()
    await expect.poll(() => highOf(page)).toBe(30 + 60)
  })

test('it is never higher than it may be and scrolls inside then', async ({ page }) => {
  await enter(page)
  await page.goto('/apps/easel/grows')
  await expect(inside(page).getByText('Berth 3')).toBeVisible()
  await page.getByRole('button', { name: 'Thirty lines' }).click()
  await expect.poll(() => highOf(page)).toBe(600)
  await expect(inside(page).getByRole('button', { name: 'One more' })).not.toBeInViewport()
  await inside(page).getByRole('button', { name: 'One more' }).scrollIntoViewIfNeeded()
  await expect(inside(page).getByRole('button', { name: 'One more' })).toBeInViewport()
})
