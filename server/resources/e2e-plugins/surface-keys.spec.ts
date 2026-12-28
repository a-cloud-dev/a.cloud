import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const LOADS_FOR_MS = 1500
const letter = (page: Page) => page.frameLocator('iframe[title="Letter"]').getByRole('textbox', { name: 'Letter' })
const drawing = (page: Page) => page.frameLocator('iframe[title="Drawing"]')
const search = (page: Page) => page.getByRole('combobox', { name: 'Search or go to' }).or(page.getByRole('dialog').getByRole('combobox'))
const keysWindow = (page: Page) => page.getByRole('dialog', { name: 'Keyboard shortcuts' })

test.beforeEach(({ page }) => enter(page))

async function searchComesLate(page: Page) {
  await page.route(/Palette-[^/]*\.js/, async (route) => {
    await new Promise((resolve) => setTimeout(resolve, LOADS_FOR_MS))
    await route.continue()
  })
}

test('letters right after Ctrl+K reach the search and not the text of a surface, however late the search comes', async ({ page }) => {
  await searchComesLate(page)
  await page.goto('/apps/easel/letter')
  await letter(page).click()
  await page.keyboard.type('Dear ')
  await page.keyboard.press('ControlOrMeta+k')
  await page.keyboard.type('harbour')
  await expect(search(page)).toHaveValue('harbour')
  await expect(search(page)).toBeFocused()
  await page.keyboard.type(' master')
  await expect(search(page)).toHaveValue('harbour master')
  await expect(letter(page)).toHaveText('Dear')
  await page.keyboard.press('Escape')
  await expect(letter(page)).toBeFocused()
})

test('letters right after Ctrl+K do not go into a field of the page either', async ({ page }) => {
  await searchComesLate(page)
  await page.goto('/apps/showcase/echo')
  const text = page.getByRole('textbox', { name: 'Name' }).first()
  await text.click()
  await page.keyboard.press('ControlOrMeta+k')
  await page.keyboard.type('harbour')
  await expect(search(page)).toHaveValue('harbour')
  await page.keyboard.press('Escape')
  await expect(text).toHaveValue('')
  await expect(text).toBeFocused()
})

test('the question mark in a surface shows the keys, and gives the keyboard back', async ({ page }) => {
  await page.goto('/apps/easel')
  const button = drawing(page).getByRole('button', { name: 'Reply' })
  await button.focus()
  await page.keyboard.press('?')
  await expect(keysWindow(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(keysWindow(page)).toBeHidden()
  await expect(page.locator('iframe[title="Drawing"]')).toBeFocused()
  await page.keyboard.press('g')
  await page.keyboard.press('f')
  await expect(page).toHaveURL(/\/files/)
})

test('while writing in a surface the keys of the page are letters', async ({ page }) => {
  await page.goto('/apps/easel')
  const answer = drawing(page).getByRole('textbox', { name: 'Answer' })
  await answer.click()
  await page.keyboard.type('why? g f')
  await expect(answer).toHaveValue('why? g f')
  await expect(keysWindow(page)).toBeHidden()
  await page.goto('/apps/easel/letter')
  await letter(page).click()
  await page.keyboard.type('why? g f')
  await expect(letter(page)).toHaveText('why? g f')
  await expect(keysWindow(page)).toBeHidden()
})
