import { expect, test, type Locator, type Page } from '@playwright/test'
import { painted } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'

const start = async (page: Page, width: number, address = '') => {
  await page.setViewportSize({ width, height: 740 })
  await enter(page)
  await page.goto(`/apps/easel/small${address}`)
  await expect(page.locator('[data-slot="page"], [data-slot="page-body"]').first()).toBeVisible()
}

const boxOf = async (part: Locator) => {
  const box = await part.boundingBox()
  if (!box) throw new Error('it has no box')
  return box
}

const scrollBy = (page: Page, down: number) =>
  page.getByRole('list', { name: 'Letters' }).evaluate((list, by) => {
    for (let around = list.parentElement; around; around = around.parentElement) if (around.scrollHeight > around.clientHeight + 1 && getComputedStyle(around).overflowY !== 'visible') return around.scrollBy(0, by)
  }, down)

for (const width of [900, 375])
  test(`the chosen tab is wholly in sight at the start, after a change and at another width, from ${width} pixels`, async ({ page }) => {
    await start(page, width)
    const list = page.getByRole('tablist', { name: 'Views' })
    const isInSight = async (name: string) => {
      await expect
        .poll(async () => {
          const [tab, room] = [await boxOf(page.getByRole('tab', { name })), await boxOf(list)]
          return tab.x >= room.x - 1 && tab.x + tab.width <= room.x + room.width + 1
        })
        .toBe(true)
    }
    await isInSight('Freigaben')
    await page.setViewportSize({ width: 340, height: 740 })
    await isInSight('Freigaben')
    await page.getByRole('tab', { name: 'Freigaben' }).press('Home')
    await isInSight('Übersicht')
  })

test('the contents inside a fold do not say their title twice', async ({ page }) => {
  await start(page, 1200)
  await expect(page.getByRole('link', { name: 'Berths' })).toBeVisible()
  await expect(page.getByText('Contents', { exact: true }).filter({ visible: true })).toHaveCount(1)
})

test('a compact choice found by words shows no label, and a chip is as high as the choice beside it', async ({ browser }) => {
  const page = await browser.newPage({ viewport: { width: 375, height: 740 }, hasTouch: true })
  await start(page, 375)
  await expect(page.getByRole('combobox', { name: 'Order found by words' })).toBeVisible()
  await expect(page.getByText('Order found by words')).toHaveCount(0)
  const chip = await boxOf(page.getByRole('button', { name: 'Unread', exact: true }))
  expect(chip.height).toBe((await boxOf(page.getByRole('button', { name: 'More filters' }))).height)
  await page.close()
})

test('on a phone the round button goes while scrolling down and comes back with the first bit up', async ({ page }) => {
  await start(page, 375)
  const round = page.locator('[data-slot="round-action"]')
  await expect(round).toHaveCSS('opacity', '1')
  await scrollBy(page, 300)
  await painted(page)
  await scrollBy(page, 100)
  await expect(round).toHaveCSS('opacity', '0')
  await scrollBy(page, -20)
  await expect(round).toHaveCSS('opacity', '1')
  await scrollBy(page, 100)
  await expect(round).toHaveCSS('opacity', '0')
  await scrollBy(page, 9000)
  await expect(round).toHaveCSS('opacity', '1')
})

test('on a phone one open thing has no bar below, and the way back says how much is unread', async ({ page }) => {
  await start(page, 375)
  const bar = page.getByRole('navigation', { name: 'Primary navigation' })
  await expect(page.getByRole('link', { name: 'Talks, 3' })).toBeVisible()
  await page.goto('/apps/easel/small/opened')
  await expect(page.getByRole('button', { name: 'Back to Talks, 7' })).toBeVisible()
  await expect(bar.getByRole('link', { name: 'Talks, 3' })).toHaveCount(0)
})

test('on a phone a dialog does not open the keyboard by itself, and its rows are 44 pixels high', async ({ browser }) => {
  const page = await browser.newPage({ viewport: { width: 375, height: 740 }, hasTouch: true })
  await start(page, 375)
  await page.getByRole('button', { name: 'Rename' }).click()
  const dialog = page.getByRole('dialog', { name: 'Rename' })
  await expect(dialog).toBeFocused()
  await expect(dialog.getByRole('textbox', { name: 'Name' })).not.toBeFocused()
  expect((await boxOf(dialog.getByRole('listitem'))).height).toBeGreaterThanOrEqual(44)
  await page.close()
})

test('on a desk the first field of a dialog has the focus', async ({ page }) => {
  await start(page, 1200)
  await page.getByRole('button', { name: 'Rename' }).click()
  await expect(page.getByRole('textbox', { name: 'Name' })).toBeFocused()
})

test('on a phone a card covers neither the title of the page nor the bar below', async ({ page }) => {
  await start(page, 375)
  await page.getByRole('button', { name: 'Ring', exact: true }).click()
  const card = await boxOf(page.locator('[data-slot="notice"]'))
  const title = await boxOf(page.getByRole('heading', { name: 'Small things' }))
  const bar = await boxOf(page.getByRole('navigation', { name: 'Primary navigation' }))
  const round = await boxOf(page.locator('[data-slot="round-action"]'))
  expect(card.y).toBeGreaterThan(title.y + title.height)
  expect(card.y + card.height).toBeLessThanOrEqual(Math.min(bar.y, round.y))
})
