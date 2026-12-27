import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

test.beforeEach(({ page }) => enter(page))

const bar = (page: Page) => page.getByRole('toolbar', { name: 'Actions for the selection' })
const tick = (page: Page, letter: number) => page.getByRole('checkbox', { name: `Letter ${letter}`, exact: false }).first().click()
const done = (page: Page) => page.getByText('Last done:')
const more = (page: Page) => bar(page).getByRole('button', { name: 'More actions' })

test('chosen rows get their bar where the filters stood, with all, clear and the actions', async ({ page }) => {
  await page.goto('/apps/easel/chosen')
  await expect(page.getByRole('searchbox', { name: 'Find a letter' })).toBeVisible()
  await expect(bar(page)).toHaveCount(0)
  await tick(page, 1)
  await expect(bar(page).getByRole('status')).toHaveText('1 selected')
  await expect(page.getByRole('searchbox', { name: 'Find a letter' })).toHaveCount(0)
  await expect(bar(page).getByRole('button', { name: 'Merge' })).toBeDisabled()

  await bar(page).getByRole('button', { name: 'Archive' }).click()
  await expect(done(page)).toHaveText('Last done: archive 1')
  await bar(page).getByRole('button', { name: 'Label' }).click()
  await page.getByRole('menuitem', { name: 'Ropes' }).click()
  await expect(done(page)).toHaveText('Last done: ropes 1')
  await more(page).click()
  await expect(page.getByRole('menuitem')).toHaveText(['Print', 'Delete'])
  await page.getByRole('menuitem', { name: 'Delete' }).click()
  await expect(done(page)).toHaveText('Last done: delete 1')

  await bar(page).getByRole('button', { name: 'Select all 40' }).click()
  await expect(bar(page).getByRole('status')).toHaveText('40 selected')
  await expect(bar(page).getByRole('button', { name: 'Select all 40' })).toHaveCount(0)
  await bar(page).getByRole('button', { name: 'Clear selection' }).click()
  await expect(bar(page)).toHaveCount(0)
})

test('the bar stays in sight while the list scrolls below it', async ({ page }) => {
  await page.goto('/apps/easel/chosen')
  await tick(page, 1)
  await page.getByText('Letter 40', { exact: true }).scrollIntoViewIfNeeded()
  await expect(page.getByText('Letter 1', { exact: true })).not.toBeInViewport()
  await expect(bar(page)).toBeInViewport({ ratio: 1 })
  const [head, stuck] = [await page.getByRole('banner').boundingBox(), await bar(page).boundingBox()]
  expect(Math.abs((stuck?.y ?? 0) - (head?.y ?? 0) - (head?.height ?? 0))).toBeLessThanOrEqual(1)
  await bar(page).getByRole('button', { name: 'Star' }).click()
  await expect(done(page)).toHaveText('Last done: star 1')
})

for (const width of [390, 320]) {
  test(`on ${width} pixels what finds no room is in the menu and works from there`, async ({ page }) => {
    await page.setViewportSize({ width, height: 700 })
    await page.goto('/apps/easel/chosen')
    await tick(page, 1)
    await tick(page, 2)
    await expect(bar(page).getByRole('button', { name: 'Archive' })).toBeVisible()
    await expect(bar(page).getByRole('button', { name: 'Report spam' })).toHaveCount(0)
    const box = await bar(page).boundingBox()
    expect((box?.x ?? 0) + (box?.width ?? width)).toBeLessThanOrEqual(width)

    await more(page).click()
    await expect(page.getByRole('menuitem').first()).toHaveText('Select all 40')
    await expect(page.getByRole('menuitem').last()).toHaveText('Delete')
    await page.getByRole('menuitem', { name: 'Report spam' }).click()
    await expect(done(page)).toHaveText('Last done: spam 2')
    await more(page).click()
    await page.getByRole('menuitem', { name: 'Select all 40' }).click()
    await expect(bar(page).getByRole('status')).toHaveText('40 selected')
  })
}

test('a panel in the bar never goes into the menu, and room that comes back is used', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 700 })
  await page.goto('/apps/easel/chosen?crowded')
  await tick(page, 1)
  await bar(page).getByRole('button', { name: 'Snooze' }).click()
  await expect(page.getByText('Until tomorrow')).toBeVisible()
  await page.keyboard.press('Escape')
  await page.setViewportSize({ width: 1200, height: 700 })
  await expect(bar(page).getByRole('button', { name: 'Report spam' })).toBeVisible()
  await expect(bar(page).getByRole('button', { name: 'Select all 40' })).toBeVisible()
})

test('Files has the same bar, and on a phone everything stays reachable', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 700 })
  await page.goto('/files')
  await page.getByRole('row').filter({ hasText: '.' }).last().click({ modifiers: ['ControlOrMeta'] })
  await expect(bar(page).getByRole('status')).toHaveText('1 selected')
  await expect(bar(page).getByRole('button', { name: 'Share' })).toBeVisible()
  const box = await bar(page).boundingBox()
  expect((box?.x ?? 0) + (box?.width ?? 320)).toBeLessThanOrEqual(320)
  await more(page).click()
  await expect(page.getByRole('menuitem', { name: 'Move to trash' })).toBeVisible()
  await page.keyboard.press('Escape')
  await bar(page).getByRole('button', { name: 'Clear selection' }).click()
  await expect(bar(page)).toHaveCount(0)
})
