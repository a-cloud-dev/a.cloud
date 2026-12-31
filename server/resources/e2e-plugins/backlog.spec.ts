import { expect, test, type Page } from '@playwright/test'
import { painted } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'

const open = async (page: Page, width: number) => {
  await page.setViewportSize({ width, height: 740 })
  await enter(page)
  await page.goto('/apps/easel/backlog')
  await expect(page.getByRole('heading', { name: 'Backlog' }).first()).toBeVisible()
}
const row = (page: Page, title: string) => page.getByRole('listitem').filter({ hasText: title })
const titles = (page: Page) => page.locator('[data-slot="item-title"]')

for (const width of [1200, 375])
  test(`marks of a row are chosen where they stand and neither open nor move it, on ${width} pixels`, async ({ page }) => {
    await open(page, width)
    const pier = row(page, 'Paint the pier')
    const height = (await pier.boundingBox())?.height
    await pier.getByRole('button', { name: 'Status: Open, change' }).click()
    await page.getByRole('menuitemcheckbox', { name: 'Done' }).click()
    await expect(page.getByText('i1 state done')).toBeVisible()
    await expect(pier.getByRole('button', { name: 'Status: Done, change' })).toBeVisible()

    const points = pier.getByRole('textbox', { name: 'Points, Paint the pier' })
    await points.fill('8')
    await points.press('Enter')
    await expect(page.getByText('i1 points 8')).toBeVisible()
    await expect(row(page, 'Count the ropes').getByRole('textbox')).toBeFocused()
    expect((await pier.boundingBox())?.height).toBe(height)

    await pier.getByRole('button', { name: /^Paint the pier/ }).click()
    await expect(page.getByText('opened i1')).toBeVisible()
  })

test('the arrows lead to the same mark of the next row, and shift with an arrow still moves the row', async ({ page }) => {
  await open(page, 1200)
  const who = (title: string) => row(page, title).getByRole('button', { name: 'Assignee: Lea Berg, change' })
  await who('Repair the crane').focus()
  await page.keyboard.press('ArrowDown')
  await expect(who('Paint the pier')).toBeFocused()
  await expect(page.getByRole('menu')).toHaveCount(0)
  await page.keyboard.press('Shift+ArrowDown')
  await expect(titles(page)).toHaveText(['Repair the crane', 'Count the ropes', 'Paint the pier'])
})

test('dragging from a mark moves nothing, and dragging from the title moves the row', async ({ page }) => {
  await open(page, 1200)
  const last = row(page, 'Count the ropes')
  await row(page, 'Repair the crane').getByRole('button', { name: 'Status: Open, change' }).dragTo(last)
  await expect(page.getByText('Nothing yet')).toBeVisible()
  await row(page, 'Repair the crane').getByText('Repair the crane').dragTo(last, { targetPosition: { x: 200, y: 30 } })
  await expect(titles(page)).toHaveText(['Paint the pier', 'Count the ropes', 'Repair the crane'])
})

test('a pull from a mark over its own menu chooses nothing, a press on an entry does', async ({ page }) => {
  await open(page, 1200)
  const mark = row(page, 'Repair the crane').getByRole('button', { name: 'Status: Open, change' })
  const box = await mark.boundingBox()
  if (!box) throw new Error('no mark')
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await page.mouse.down()
  const entry = page.getByRole('menuitemcheckbox', { name: 'Done' })
  await painted(page)
  const over = (await entry.isVisible()) ? await entry.boundingBox() : null
  await page.mouse.move(over ? over.x + over.width / 2 : box.x, over ? over.y + over.height / 2 : box.y + 120, { steps: 12 })
  await page.mouse.up()
  await expect(page.getByText('Nothing yet')).toBeVisible()
  await expect(mark).toBeVisible()
  if (!(await entry.isVisible())) await mark.click()
  await entry.click()
  await expect(row(page, 'Repair the crane').getByRole('button', { name: 'Status: Done, change' })).toBeVisible()
})

test('a finger has 44 pixels for a mark and the row stays as high', async ({ browser }) => {
  const page = await browser.newPage({ viewport: { width: 375, height: 740 }, hasTouch: true })
  await open(page, 375)
  const mark = row(page, 'Paint the pier').getByRole('button', { name: 'Assignee: Lea Berg, change' })
  const box = await mark.boundingBox()
  if (!box) throw new Error('no mark')
  const middle = box.y + box.height / 2
  for (const y of [middle - 21, middle + 21]) {
    const hit = await page.evaluate(([x, at]) => document.elementFromPoint(x, at)?.closest('button')?.getAttribute('aria-label'), [box.x + box.width / 2, y] as const)
    expect(hit).toBe('Assignee: Lea Berg, change')
  }
  const cut = await row(page, 'Paint the pier').locator('[data-slot="status-chip"]').evaluate((chip) => chip.scrollWidth - chip.clientWidth)
  expect(cut).toBeLessThanOrEqual(0)
  await page.close()
})

test('a long text that begins like an address is copied as it stands', async ({ page, context, browserName }) => {
  test.skip(browserName !== 'chromium', 'only Chromium lets a test read the clipboard')
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await open(page, 1200)
  await page.getByRole('button', { name: 'Message' }).click()
  await page.getByRole('menuitem', { name: 'Copy text' }).click()
  await expect(page.getByText('Copied', { exact: false }).first()).toBeVisible()
  const copied = await page.evaluate(() => navigator.clipboard.readText())
  expect(copied).toHaveLength(6020)
  expect(copied.startsWith('/not an address: ')).toBe(true)
})
