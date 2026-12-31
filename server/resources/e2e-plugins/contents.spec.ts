import { expect, test, type Locator, type Page } from '@playwright/test'
import { painted } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'

const boxOf = async (part: Locator) => {
  const box = await part.boundingBox()
  if (!box) throw new Error('it has no box')
  return box
}

const start = async (page: Page, width: number) => {
  await page.setViewportSize({ width, height: 740 })
  await enter(page)
  await page.goto('/apps/easel/harbour?deep')
  await expect(page.getByRole('heading', { name: 'Berths', exact: true })).toBeVisible()
}

const contents = (page: Page) => page.getByRole('navigation', { name: 'Contents' })
const entries = (page: Page) => contents(page).locator('ol').getByRole('button')

test('with the side bar open at 1440 pixels the headings stand beside a readable text, and long ones wrap', async ({ page }) => {
  await start(page, 1440)
  await expect(contents(page).locator('ol')).toBeVisible()
  const text = await boxOf(page.locator('.ProseMirror'))
  const list = await boxOf(contents(page))
  expect(list.x).toBeGreaterThanOrEqual(text.x + text.width)
  expect(list.width).toBeGreaterThan(160)
  expect(list.x + list.width).toBeLessThanOrEqual(1440)
  const long = entries(page).filter({ hasText: 'Harbour regulations' })
  expect((await boxOf(long)).height).toBeGreaterThan(40)
  expect(await long.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true)
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
})

test('headings in a panel, a table and a fold are in the list as they are read, and a closed fold opens', async ({ page }) => {
  await start(page, 1440)
  const words = await entries(page).allTextContents()
  expect(words.slice(0, 5)).toEqual(['Berths', 'In a panel', 'In a cell', 'In a closed fold', 'Harbour regulations and their consequences for visitors'])
  const folded = page.getByRole('heading', { name: 'In a closed fold' })
  await expect(folded).toBeHidden()
  await entries(page).filter({ hasText: 'In a closed fold' }).click()
  await expect(folded).toBeInViewport()
  await expect(page.getByRole('button', { name: 'What the pilots asked' })).toHaveAttribute('aria-expanded', 'true')
  await expect(entries(page).filter({ hasText: 'In a closed fold' })).toHaveAttribute('aria-current', 'location')
})

test('a list longer than the window follows its marked entry, and the page stays where it is', async ({ page }) => {
  await start(page, 1440)
  const heading = page.getByRole('heading', { name: 'Quay 30', exact: true })
  await heading.evaluate((element) => element.scrollIntoView({ block: 'start' }))
  const marked = contents(page).locator('[aria-current="location"]')
  await expect(marked).toHaveText('Quay 30')
  await expect(marked).toBeInViewport({ ratio: 1 })
  const before = (await boxOf(heading)).y
  await painted(page)
  expect((await boxOf(heading)).y).toBe(before)
})

test('the closed list above a text is 44 pixels high for a finger', async ({ browser }) => {
  const page = await browser.newPage({ viewport: { width: 375, height: 740 }, hasTouch: true })
  await start(page, 375)
  expect((await boxOf(contents(page).getByRole('button', { name: 'Contents' }))).height).toBe(44)
  await page.close()
})
