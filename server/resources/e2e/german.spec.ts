import { expect, test } from '@playwright/test'
import { ADMIN, row, seedWorkspace } from './helpers'

test.use({ locale: 'de-DE', storageState: { cookies: [], origins: [] } })

test('the interface follows the browser language and uses du', async ({ page }) => {
  await page.goto('/login')
  await expect(page.getByRole('heading', { name: 'Bei a.cloud anmelden' })).toBeVisible()
  await page.getByLabel('Benutzername oder E-Mail').fill(ADMIN.login)
  await page.getByLabel('Passwort', { exact: true }).fill(ADMIN.password)
  await page.getByRole('button', { name: 'Anmelden', exact: true }).click()
  await expect(page).toHaveURL(/\/files/, { timeout: 90_000 })
  await expect(page.getByRole('link', { name: 'Meine Dateien' }).first()).toBeVisible()
  const { folderId } = await seedWorkspace(page, 'Deutsch')
  await page.goto(`/files/folders/${folderId}`)
  await row(page, /notes\.txt/).click()
  await expect(page.getByText('1 ausgewählt')).toBeVisible()
  await page.keyboard.press('Delete')
  await expect(page.locator('[data-sonner-toast]').filter({ hasText: 'In den Papierkorb verschoben' })).toBeVisible()
  await page.getByRole('button', { name: 'Rückgängig' }).click()
  await expect(row(page, /notes\.txt/)).toBeVisible()
  await page.getByRole('button', { name: 'Neu', exact: true }).first().click()
  await expect(page.getByRole('menuitem', { name: 'Neuer Ordner' })).toBeVisible()
  await page.keyboard.press('Escape')
  await page.goto('/files/trash')
  await expect(page.getByRole('heading', { name: 'Papierkorb', level: 1 })).toBeVisible()
})
