import { expect, test } from './fixtures'
import { ADMIN, PNG, row, seedWorkspace } from './helpers'

test.use({ locale: 'de-DE' })

test.beforeEach(async ({ page }) => {
  await page.goto('/files')
  if (page.url().includes('/login')) {
    await page.getByLabel('Benutzername oder E-Mail').fill(ADMIN.login)
    await page.getByLabel('Passwort', { exact: true }).fill(ADMIN.password)
    await page.getByRole('button', { name: 'Anmelden', exact: true }).click()
    await expect(page).toHaveURL(/\/files/)
  }
})

test('Dateien: umbenennen, verschieben, kopieren, markieren, Papierkorb auf Deutsch', async ({ page }) => {
  const { folderId } = await seedWorkspace(page, 'Deutsch')
  await page.goto(`/files/folders/${folderId}`)
  await row(page, /notes\.txt/).click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Zu Markiert hinzufügen' }).click()
  await expect(page.locator('[data-sonner-toast]').filter({ hasText: 'Zu Markiert hinzugefügt' })).toBeVisible()
  await row(page, /budget\.csv/).click()
  await page.keyboard.press('F2')
  const name = page.getByRole('textbox', { name: 'Name' })
  await name.fill('Budget-final.csv')
  await name.press('Enter')
  await expect(row(page, /Budget-final\.csv/)).toBeVisible()
  await row(page, /photo\.png/).click()
  await page.getByRole('button', { name: 'Verschieben nach …' }).click()
  const move = page.getByRole('dialog', { name: /1 Element verschieben/ })
  await move.getByRole('button', { name: 'Contracts', exact: true }).click()
  await move.getByRole('button', { name: 'Nach Contracts verschieben' }).click()
  await expect(row(page, /photo\.png/)).toHaveCount(0)
  await row(page, /notes\.txt/).click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Kopie erstellen' }).click()
  await expect(row(page, /Kopie von notes\.txt/)).toBeVisible()
})

test('Hochladen und Teilen auf Deutsch', async ({ page }) => {
  const { folderId } = await seedWorkspace(page, 'Teilen')
  await page.goto(`/files/folders/${folderId}`)
  await page.getByRole('button', { name: 'Neu', exact: true }).first().click()
  const chooser = page.waitForEvent('filechooser')
  await page.getByRole('menuitem', { name: 'Datei hochladen' }).click()
  await (await chooser).setFiles([{ name: 'neu.png', mimeType: 'image/png', buffer: PNG }])
  await expect(page.getByRole('region', { name: 'Uploads' }).getByText('1 Upload abgeschlossen')).toBeVisible()
  await row(page, /notes\.txt/).click()
  await page.getByRole('button', { name: 'Freigeben', exact: true }).first().click()
  const share = page.getByRole('dialog', { name: /„notes\.txt“ freigeben/ })
  await expect(share.getByText('Allgemeiner Zugriff')).toBeVisible()
  await page.keyboard.press('Escape')
  await page.getByRole('combobox', { name: 'In Dateien suchen' }).fill('budget')
  await expect(page.getByRole('listbox', { name: 'Vorschläge' })).toBeVisible()
})

test('Konto und Verwaltung auf Deutsch', async ({ page }) => {
  await page.goto('/account')
  await expect(page.getByRole('heading', { name: 'Persönliche Daten' })).toBeVisible()
  await page.goto('/admin/users')
  await expect(page.getByRole('button', { name: 'Benutzer hinzufügen' })).toBeVisible()
  await page.goto('/admin/team-folders')
  await expect(page.getByRole('heading', { name: 'Teamordner' })).toBeVisible()
})
