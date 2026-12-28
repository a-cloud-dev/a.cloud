import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const undo = (page: Page) => page.locator('[data-sonner-toast]').getByRole('button', { name: 'Undo' })
const kept = (page: Page, count: number) => expect(page.getByText(`Kept: ${count}`)).toBeAttached()

async function tapInTheMiddle(page: Page, isFinger: boolean) {
  await expect(undo(page)).toBeVisible()
  await expect.poll(async () => {
    const before = await undo(page).boundingBox()
    await page.waitForTimeout(100)
    return JSON.stringify(before) === JSON.stringify(await undo(page).boundingBox())
  }).toBe(true)
  const box = await undo(page).boundingBox()
  if (!box) throw new Error('no undo in sight')
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2]
  await (isFinger ? page.touchscreen.tap(x, y) : page.mouse.click(x, y))
}

for (const isFinger of [true, false])
  test.describe(isFinger ? 'with a finger' : 'with a mouse', () => {
    test.use(isFinger ? { hasTouch: true, viewport: { width: 375, height: 740 } } : { viewport: { width: 1000, height: 740 } })

    for (const shape of ['panel', 'dialog', 'popover'])
      test(`undo works while a ${shape} is open, which stays`, async ({ page }) => {
        await enter(page)
        await page.goto(`/apps/easel/undone?shape=${shape}`)
        await page.getByRole('button', { name: 'Comments' }).click()
        await page.getByRole('button', { name: 'Delete First' }).click()
        await kept(page, 2)
        await tapInTheMiddle(page, isFinger)
        await kept(page, 3)
        await expect(undo(page)).toBeHidden()
        await expect(page.getByRole('button', { name: 'Delete First' })).toBeVisible()
      })
  })

for (const shape of ['panel', 'dialog'])
  test(`undo is reached with alt and t while a ${shape} holds the keys, and the focus comes back`, async ({ page }) => {
    await page.setViewportSize({ width: 375, height: 740 })
    await enter(page)
    await page.goto(`/apps/easel/undone?shape=${shape}`)
    await page.getByRole('button', { name: 'Comments' }).click()
    await page.getByRole('button', { name: 'Delete First' }).press('Enter')
    await expect(undo(page)).toBeVisible()
    await page.keyboard.press('Alt+t')
    await expect(undo(page)).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(undo(page)).not.toBeFocused()
    await expect(page.getByRole('dialog')).toBeVisible()
    await page.keyboard.press('Alt+t')
    await expect(undo(page)).toBeFocused()
    await page.keyboard.press('Enter')
    await kept(page, 3)
    await expect(page.getByRole('dialog')).toBeVisible()
    expect(await page.evaluate(() => document.activeElement?.closest('[role="dialog"]') !== null)).toBe(true)
  })

test('undo works over the search and the menu of a.cloud on a phone', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 740 })
  await enter(page)
  for (const name of ['Search', 'Main menu']) {
    await page.goto('/apps/easel/undone')
    await page.getByRole('button', { name: 'Comments' }).click()
    await page.getByRole('button', { name: 'Delete First' }).click()
    await page.getByRole('button', { name: 'Close', exact: true }).click()
    await page.getByRole('banner').getByRole('button', { name, exact: true }).click()
    await expect(page.getByRole('dialog')).toBeVisible()
    await tapInTheMiddle(page, false)
    await expect(page.getByRole('dialog')).toBeVisible()
    await kept(page, 3)
  }
})

for (const width of [375, 1440])
  test(`lines of fields keep the margin of a filled page at ${width} pixels, and the surface has none`, async ({ page }) => {
    await page.setViewportSize({ width, height: 740 })
    await enter(page)
    await page.goto('/apps/easel/lines')
    const body = await page.locator('[data-slot="page-body"]').boundingBox()
    for (const name of ['To', 'Name', 'Subject']) {
      const label = await page.getByText(name, { exact: true }).boundingBox()
      expect((label?.x ?? 0) - (body?.x ?? 0)).toBe(width < 768 ? 16 : 24)
    }
    const surface = await page.locator('iframe[title="Letter"]').boundingBox()
    expect(surface?.x).toBe(body?.x)
    expect(surface?.width).toBe(body?.width)
  })
