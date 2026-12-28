import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const start = async (page: Page, width: number) => {
  await page.setViewportSize({ width, height: 740 })
  await enter(page)
  await page.goto('/apps/easel/epics')
  await expect(page.getByRole('list', { name: 'Tasks' }).getByRole('listitem')).toHaveCount(3)
}

const rowOf = (page: Page, title: string) => page.getByRole('list', { name: 'Tasks' }).getByRole('listitem').filter({ hasText: title })
const leftOf = (page: Page) =>
  page.getByRole('list', { name: 'Tasks' }).getByRole('listitem').evaluateAll((rows) => rows.map((row) => Math.round([...row.querySelectorAll('[data-slot=sign-on-narrow]')].at(-1)?.getBoundingClientRect().left ?? -1)))

test('a mark with a sign says its name where the list has room, and in all rows only the sign where it has not', async ({ page }) => {
  await start(page, 1440)
  const crane = rowOf(page, 'Repair the crane')
  await expect(crane.getByText('Harbour in summer')).toBeVisible()
  await expect(crane.getByText('Lea Berg')).toBeVisible()
  expect(new Set(await leftOf(page)).size).toBe(1)
  await page.setViewportSize({ width: 1024, height: 740 })
  for (const title of ['Repair the crane', 'Paint the pier', 'Count the ropes']) {
    const row = rowOf(page, title)
    await expect(row.getByText('Lea Berg')).toBeHidden()
    await expect(row.locator('[data-slot=tag]')).toBeHidden()
    await expect(row.getByRole('img', { name: 'Lea Berg' })).toBeVisible()
  }
  const sign = crane.getByRole('img', { name: 'Harbour in summer' })
  const box = await sign.boundingBox()
  expect(box?.width).toBeLessThanOrEqual(24)
  expect(new Set(await leftOf(page)).size).toBe(1)
  await expect.poll(() => crane.locator('[data-slot=sign-on-narrow]').first().evaluate((mark) => mark.getBoundingClientRect().width)).toBeLessThanOrEqual(24)
  await sign.hover()
  await expect(page.getByRole('tooltip', { name: 'Harbour in summer' })).toBeVisible()
})

test('a line with a single known point shows that point', async ({ page }) => {
  await start(page, 1200)
  const point = page.locator('[data-slot=chart-plot] [data-series=open] circle')
  await expect(point).toHaveCount(1)
  expect((await point.boundingBox())?.width).toBeGreaterThanOrEqual(6)
})
