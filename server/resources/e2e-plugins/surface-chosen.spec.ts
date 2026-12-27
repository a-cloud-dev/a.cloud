import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const inside = (page: Page) => page.frameLocator('iframe[title="Drawing"]')
const bar = (page: Page) => inside(page).getByRole('toolbar', { name: 'Actions for the selection' })
const done = (page: Page) => inside(page).locator('output')
const more = (page: Page) => bar(page).getByRole('button', { name: 'More actions' })

test.beforeEach(async ({ page }) => {
  await enter(page)
  await page.goto('/apps/easel/both')
  await expect(bar(page)).toBeVisible()
})

test('a surface shows how many are chosen, in the words of a.cloud, and acts on them', async ({ page }) => {
  await expect(bar(page).getByRole('status')).toHaveText('3 selected')
  await bar(page).getByRole('button', { name: 'Archive' }).click()
  await expect(done(page)).toHaveText('archive 3')
  await expect(bar(page).getByRole('button', { name: 'Merge' })).toBeDisabled()
  await bar(page).getByRole('button', { name: 'Label' }).click()
  await page.getByRole('menuitem', { name: 'Ropes' }).click()
  await expect(done(page)).toHaveText('ropes 3')
  await more(page).click()
  await expect(page.getByRole('menuitem')).toHaveText(['Print', 'Delete'])
  await page.getByRole('menuitem', { name: 'Print' }).click()
  await expect(done(page)).toHaveText('print 3')

  await bar(page).getByRole('button', { name: 'Select all 40' }).click()
  await expect(bar(page).getByRole('status')).toHaveText('40 selected')
  await expect(bar(page).getByRole('button', { name: 'Select all 40' })).toHaveCount(0)
  await bar(page).getByRole('button', { name: 'Clear selection' }).click()
  await expect(bar(page)).toHaveCount(0)
  await inside(page).getByRole('checkbox', { name: 'Letter 5' }).check()
  await expect(bar(page).getByRole('status')).toHaveText('1 selected')
})

test('it stays at the edge of the list while that scrolls', async ({ page }) => {
  const list = inside(page).locator('div.ac-scroll')
  await list.evaluate((one) => one.scrollTo(0, 600))
  await expect.poll(() => bar(page).evaluate((one) => one.getBoundingClientRect().top - (one.closest('.ac-scroll')?.getBoundingClientRect().top ?? 0))).toBe(0)
})

test('without room the actions fold into its menu, the last ones first, and those with a menu still open it', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 800 })
  await page.reload()
  await expect(bar(page).getByRole('button', { name: 'Report spam' })).toHaveCount(0)
  expect(await bar(page).evaluate((one) => one.scrollWidth <= (one.parentElement?.clientWidth ?? 0))).toBe(true)
  await more(page).click()
  await expect(page.getByRole('menuitem', { name: 'Select all 40' })).toBeVisible()
  await page.getByRole('menuitem', { name: 'Report spam' }).click()
  await expect(done(page)).toHaveText('spam 3')

  await page.setViewportSize({ width: 320, height: 800 })
  await expect(bar(page).getByRole('button', { name: 'Label' })).toHaveCount(0)
  await more(page).click()
  await page.getByRole('menuitem', { name: 'Label' }).click()
  await page.getByRole('menuitem', { name: 'Harbour' }).click()
  await expect(done(page)).toHaveText('harbour 3')
  await page.setViewportSize({ width: 1280, height: 800 })
  await expect(bar(page).getByRole('button', { name: 'Report spam' })).toBeVisible()
})

test('from the keyboard the focus stays where it was when the number changes', async ({ page }) => {
  const star = bar(page).getByRole('button', { name: 'Star' })
  await star.focus()
  await page.keyboard.press('Enter')
  await expect(done(page)).toHaveText('star 3')
  await bar(page).getByRole('button', { name: 'Select all 40' }).press('Enter')
  await expect(bar(page).getByRole('status')).toHaveText('40 selected')
  await expect(more(page)).toBeFocused()
})
