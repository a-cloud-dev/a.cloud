import type { Page } from '@playwright/test'
import { SIGNED_OUT, expect, test } from './fixtures'
import { row, seedWorkspace, signIn } from './helpers'

const SLOW_MS = 1500

async function slowDown(page: Page, address: RegExp) {
  await page.route(address, async (route) => {
    await new Promise((done) => setTimeout(done, SLOW_MS))
    await route.continue()
  })
}

async function renameInAFolder(page: Page) {
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'Late')
  await page.goto(`/files/folders/${folderId}`)
  await expect(row(page, /photo\.png/)).toBeVisible()
  await slowDown(page, /\/files\/\d+\/relocate$/)
  await slowDown(page, /\/assets\/\w*Dialogs?-.*\.js$/)
  await row(page, /budget\.csv/).click()
  await page.keyboard.press('F2')
  const name = page.getByRole('textbox', { name: 'Name' })
  await name.fill('Budget-final.csv')
  const saved = page.waitForResponse((response) => response.url().endsWith('/relocate'))
  await name.press('Enter')
  await expect(row(page, /Budget-final\.csv/)).toBeVisible()
  return saved
}

async function opensWhileARenameIsSaved(page: Page, button: string, title: RegExp) {
  const saved = renameInAFolder(page)
  await expect(row(page, /Budget-final\.csv/)).toBeVisible({ timeout: 60_000 })
  await row(page, /photo\.png/).click()
  await page.getByRole('button', { name: button, exact: true }).first().click()

  await saved
  await expect(page.locator('[data-sonner-toast]').filter({ hasText: 'Renamed' })).toBeVisible()
  await expect(page.getByRole('dialog', { name: title })).toBeVisible()
}

test('Move to… asked for while a rename is still being saved opens its dialog and keeps it', ({ page }) => opensWhileARenameIsSaved(page, 'Move to…', /Move 1 item/))

test('Share asked for while a rename is still being saved opens its dialog and keeps it', ({ page }) => opensWhileARenameIsSaved(page, 'Share', /Share/))

test.describe('freshly signed in', () => {
  test.use({ storageState: SIGNED_OUT })

  test('a question asked while the answer to another is on its way stays', async ({ page, person }) => {
    await signIn(page, person.login, person.password)
    await page.goto('/account/apps')
    for (const name of ['Phone', 'Tablet']) {
      await page.getByLabel('Name of the app or device').fill(name)
      await page.getByRole('button', { name: 'Create' }).click()
      await expect(page.getByRole('button', { name: `Revoke ${name}` })).toBeVisible()
    }
    await slowDown(page, /\/account\/apps\/\d+$/)
    await page.getByRole('button', { name: 'Revoke Phone' }).click()
    await page.getByRole('group', { name: /Phone/ }).getByRole('button', { name: 'Revoke' }).click()
    await page.getByRole('button', { name: 'Revoke Tablet' }).click()

    await expect(page.getByRole('button', { name: 'Revoke Phone' })).toHaveCount(0)
    await expect(page.getByRole('group', { name: /Tablet/ })).toBeVisible()
  })
})
