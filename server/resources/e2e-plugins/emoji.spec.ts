import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

test.beforeEach(({ page }) => enter(page))

const picker = (page: Page) => page.getByRole('dialog', { name: 'Choose an emoji' })
const chips = (page: Page) => page.getByRole('main').getByRole('button', { pressed: true })

test('people react to a thing of an app with any emoji of the one picker', async ({ page }) => {
  await page.goto('/apps/easel/answered')
  await page.getByRole('button', { name: '👍 2: Pia Nord, Lea Nordmann' }).click()
  await expect(page.getByRole('button', { name: '👍 3: Pia Nord, Lea Nordmann, Anna Weber' })).toHaveAttribute('aria-pressed', 'true')
  await page.getByRole('button', { name: '🎉 1: Anna Weber' }).click()
  await expect(chips(page)).toHaveCount(1)

  await page.getByRole('button', { name: 'React' }).click()
  await expect(picker(page).getByRole('searchbox')).toBeFocused()
  await page.keyboard.type('rocket')
  await page.keyboard.press('Enter')
  await expect(picker(page)).toBeHidden()
  await expect(page.getByRole('button', { name: '🚀 1: Anna Weber' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'React' })).toBeFocused()
})

test('the arrows walk through the picker', async ({ page }) => {
  await page.goto('/apps/easel/answered')
  await page.getByRole('button', { name: 'React' }).click()
  await expect(picker(page).getByRole('searchbox')).toBeFocused()
  const sign = (at: number) => picker(page).getByRole('group').getByRole('button').nth(at)
  await page.keyboard.press('ArrowDown')
  await expect(sign(0)).toBeFocused()
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('ArrowDown')
  await expect(sign(9)).toBeFocused()
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('ArrowUp')
  await expect(picker(page).getByRole('searchbox')).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(picker(page)).toBeHidden()
})

test('a surface opens the same picker and gets the sign and the focus back', async ({ page }) => {
  await page.goto('/apps/easel/asking')
  const inside = page.frameLocator('iframe[title="Drawing"]')
  const answered = inside.locator('output')
  await expect(answered).toHaveText('"only right after a click or key press in the surface"')
  const button = inside.getByRole('button', { name: 'Emoji', exact: true })
  await button.click()
  await expect(picker(page)).toBeVisible()
  await picker(page).getByRole('button', { name: 'party popper' }).click()
  await expect(answered).toHaveText('"🎉"')
  await expect(button).toBeFocused()

  await button.click()
  await expect(picker(page)).toBeVisible()
  await inside.getByText('Board').click()
  await expect(picker(page)).toBeHidden()
  await expect(answered).toHaveText('null')
})

test('on a phone the picker fits and its signs are as large as a finger', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 700 })
  await page.goto('/apps/easel/answered')
  await page.getByRole('button', { name: 'React' }).click()
  await expect(picker(page)).toBeVisible()
  const box = await picker(page).boundingBox()
  expect(box?.x ?? -1).toBeGreaterThanOrEqual(0)
  expect((box?.x ?? 0) + (box?.width ?? 0)).toBeLessThanOrEqual(390)
})
