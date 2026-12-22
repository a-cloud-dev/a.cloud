import type { ChildProcess } from 'node:child_process'
import { expect, test, type Locator, type Page } from '@playwright/test'
import { GALLERY, startGallery, stopGallery } from './support/gallery'

test.use({ storageState: { cookies: [], origins: [] }, baseURL: GALLERY })

let gallery: ChildProcess | null = null

test.beforeAll(async () => {
  gallery = await startGallery()
})

test.afterAll(() => stopGallery(gallery))

test.beforeEach(async ({ page }) => {
  await page.goto('/gallery.html')
})

const trigger = (page: Page): Locator => page.getByRole('button', { name: 'Open menu' })
const openMenu = (page: Page): Locator => page.locator('[role=menu][data-state=open]')

async function centre(locator: Locator): Promise<{ x: number; y: number }> {
  const box = await locator.boundingBox()
  if (!box) throw new Error('not on screen')
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

async function settled(page: Page): Promise<void> {
  await page.evaluate(() => Promise.allSettled(document.getAnimations().filter((animation) => animation.effect?.getTiming().iterations !== Infinity).map((animation) => animation.finished)))
  await page.evaluate(() => new Promise((resolve) => setTimeout(resolve, 50)))
}

test('a menu reopened while it fades out stays open and takes the keyboard', async ({ page }) => {
  await trigger(page).click()
  const entry = page.getByRole('menuitem', { name: 'Plain entry' })
  await settled(page)
  const from = await centre(entry)
  const to = await centre(trigger(page))
  for (let round = 0; round < 15; round += 1) {
    await page.mouse.click(from.x, from.y)
    await page.mouse.click(to.x, to.y)
    await settled(page)
    await expect(page.getByRole('menu')).toHaveCount(1)
    await expect(openMenu(page)).toBeFocused()
    await page.keyboard.press('ArrowDown')
    await expect(entry).toBeFocused()
  }
})

test('the trigger closes its open menu and an outside click does not pull focus back', async ({ page }) => {
  await trigger(page).click()
  await expect(openMenu(page)).toBeVisible()
  await trigger(page).click()
  await expect(page.getByRole('menu')).toHaveCount(0)
  await trigger(page).click()
  await expect(openMenu(page)).toBeVisible()
  await page.getByRole('heading', { name: 'Select', exact: true }).click()
  await expect(page.getByRole('menu')).toHaveCount(0)
  await settled(page)
  await expect(trigger(page)).not.toBeFocused()
})

for (const key of ['Escape', 'Enter']) {
  test(`${key} in a menu opened with the keyboard returns focus to the trigger`, async ({ page }) => {
    await trigger(page).focus()
    for (let round = 0; round < 3; round += 1) {
      await page.keyboard.press('Enter')
      await expect(page.getByRole('menuitem', { name: 'Plain entry' })).toBeFocused()
      await page.keyboard.press(key)
      await expect(page.getByRole('menu')).toHaveCount(0)
      await expect(trigger(page)).toBeFocused()
    }
  })
}

test('a menu that does not restore focus leaves the trigger alone', async ({ page }) => {
  const split = page.getByRole('button', { name: 'Split menu' })
  await split.focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('menuitem', { name: 'Plain entry' })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('menu')).toHaveCount(0)
  await settled(page)
  await expect(split).not.toBeFocused()
})
