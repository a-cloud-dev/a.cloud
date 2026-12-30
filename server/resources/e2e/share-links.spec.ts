import type { Page } from '@playwright/test'
import { sql } from '../../scripts/real-server'
import { expect, test } from './fixtures'
import { row, seedWorkspace, signIn } from './helpers'

const rule = (databaseUrl: string, key: string, value: string) => sql(databaseUrl, `INSERT INTO settings (key, value) VALUES ('${key}', '${value}') ON CONFLICT (key) DO UPDATE SET value = excluded.value`)

async function shareDialog(page: Page) {
  const { folderId } = await seedWorkspace(page, 'Links')
  await page.goto(`/files/folders/${folderId}`)
  await row(page, /notes\.txt/).click()
  await page.getByRole('button', { name: 'Share', exact: true }).first().click()
  return page.getByRole('dialog', { name: /Share “notes\.txt”/ })
}

async function anyoneWithTheLink(page: Page) {
  await page.getByRole('button', { name: 'General access' }).click()
  await page.getByRole('menuitem', { name: 'Anyone with the link' }).click()
}

test('a link is made where the server demands a password and an end', async ({ page, cloud }) => {
  await signIn(page)
  rule(cloud.databaseUrl, 'links.password_required', 'true')
  rule(cloud.databaseUrl, 'links.expiry_days', '7')
  const dialog = await shareDialog(page)

  await anyoneWithTheLink(page)

  await expect(dialog.getByText('Links on this server need a password.')).toBeVisible()
  await expect(dialog.getByText('Without a date of your own they end after 7 days.')).toBeVisible()
  await dialog.getByLabel('New password').fill('open sesame')
  await dialog.getByRole('button', { name: 'Create link' }).click()
  await expect(dialog.getByRole('switch', { name: 'Protect with a password' })).toBeChecked()
  await expect(dialog.getByRole('switch', { name: 'Protect with a password' })).toBeDisabled()
  await expect(dialog.getByRole('textbox', { name: 'Link expires' })).not.toHaveValue('')
  rule(cloud.databaseUrl, 'links.password_required', 'false')
  rule(cloud.databaseUrl, 'links.expiry_days', '0')
})

test('a link offers no role that visitors do not get', async ({ page }) => {
  await signIn(page)
  const dialog = await shareDialog(page)

  await anyoneWithTheLink(page)

  await expect(dialog.getByRole('switch', { name: 'Protect with a password' })).toBeVisible()
  await expect(dialog.getByRole('region', { name: 'General access' }).getByText('Viewer', { exact: true })).toHaveCount(0)
})
