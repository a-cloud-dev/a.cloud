import { expect, test, type Locator, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const boxOf = async (part: Locator) => {
  const box = await part.boundingBox()
  if (!box) throw new Error('it has no box')
  return box
}

const start = async (page: Page, address: string, width: number) => {
  await page.setViewportSize({ width, height: 740 })
  await enter(page)
  await page.goto(`/apps/easel/${address}`)
}

test('the number at the way back stands wholly inside the bar on a phone', async ({ browser }) => {
  const page = await browser.newPage({ viewport: { width: 375, height: 740 }, hasTouch: true })
  await start(page, 'outbox/opened', 375)
  const bar = await boxOf(page.getByRole('banner'))
  const number = await boxOf(page.getByRole('banner').getByText('7', { exact: true }))
  expect(number.y).toBeGreaterThanOrEqual(bar.y)
  expect(number.y + number.height).toBeLessThanOrEqual(bar.y + bar.height)
  await page.close()
})

for (const width of [1000, 800])
  test(`in a narrow place beside a list the name stays whole, and tabs without room go into more, on ${width} pixels`, async ({ page }) => {
    await start(page, 'crew?beside', width)
    const title = page.locator('[data-slot="page-title"]')
    await expect(title).toBeVisible()
    const isWhole = (part: Locator) => part.evaluate((element) => element.scrollWidth <= element.clientWidth)
    const tabs = page.getByRole('tablist', { name: 'Views' })
    const more = page.locator('[data-slot="page-head"]').getByRole('button', { name: 'More', exact: true })
    await expect(more).toBeVisible()
    expect(await isWhole(title)).toBe(true)
    expect(await isWhole(tabs)).toBe(true)
    const head = await boxOf(page.locator('[data-slot="page-head"]'))
    expect(head.height).toBeLessThanOrEqual(56)
    await more.click()
    await page.getByRole('menuitem', { name: 'Members of it' }).click()
    await expect(tabs.getByRole('tab', { name: 'Members of it' })).toHaveAttribute('aria-selected', 'true')
    await expect(tabs.getByRole('tab', { name: 'Members of it' })).toBeInViewport({ ratio: 1 })
    expect(await isWhole(title)).toBe(true)
    await page.setViewportSize({ width: 1500, height: 740 })
    await expect(more).toHaveCount(0)
    await expect(tabs.getByRole('tab')).toHaveCount(6)
  })
