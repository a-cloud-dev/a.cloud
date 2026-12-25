import { expect, test } from '@playwright/test'
import { row, seedWorkspace, signIn } from './helpers'

test.beforeEach(async ({ page }) => {
  await signIn(page)
})

test('the file list is usable with the keyboard alone', async ({ page }) => {
  const { folderId } = await seedWorkspace(page, 'Keys')
  await page.goto(`/files/folders/${folderId}`)
  await page.getByRole('grid').focus()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('status').filter({ hasText: 'selected' })).toContainText('1 selected')
  await page.keyboard.press('Shift+ArrowDown')
  await expect(page.getByRole('status').filter({ hasText: 'selected' })).toContainText('2 selected')
  await page.keyboard.press('Escape')
  await page.keyboard.press('Control+a')
  await expect(page.getByRole('status').filter({ hasText: 'selected' })).toContainText('4 selected')
  await page.keyboard.press('Escape')
  await row(page, /notes\.txt/).click()
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/open=/)
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page).not.toHaveURL(/open=/)
})

test('the search box opens with the slash key and the command palette-free path works', async ({ page }) => {
  await page.goto('/files')
  await expect(async () => {
    await page.keyboard.press('/')
    await expect(page.getByRole('combobox', { name: 'Search in files' })).toBeFocused({ timeout: 1000 })
  }).toPass()
  await page.keyboard.type('zzz-nothing')
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/files\/search\?q=zzz-nothing/)
})

test('menus close with escape and return focus to the trigger', async ({ page }) => {
  await page.goto('/files')
  const create = page.getByRole('button', { name: 'New', exact: true }).first()
  await create.click()
  await expect(page.getByRole('menuitem', { name: 'New folder' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('menuitem', { name: 'New folder' })).toHaveCount(0)
  await expect(create).toBeFocused()
})

test('letters typed right after the first Ctrl+K are in the search, also on a slow line', async ({ page }) => {
  await page.route('**/assets/Palette-*.js', async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 1000))
    await route.continue()
  })
  await page.goto('/home')
  await expect(page.getByRole('button', { name: /Account of/ })).toBeVisible()
  await page.waitForTimeout(5000)

  await page.keyboard.press('Control+k')
  await page.keyboard.type('pier', { delay: 60 })

  await expect(page.getByRole('dialog').getByRole('combobox')).toHaveValue('pier')
})
