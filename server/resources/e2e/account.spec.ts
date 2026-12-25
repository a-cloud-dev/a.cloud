import { SIGNED_OUT, expect, test } from './fixtures'
import { signIn, unique } from './helpers'

test.use({ storageState: SIGNED_OUT })

test.beforeEach(async ({ page, person }) => {
  await signIn(page, person.login, person.password)
})

test('app passwords: the secret is shown once and can be revoked', async ({ page }) => {
  await page.goto('/account/apps')
  const name = unique('Laptop')
  await page.getByLabel('App name').fill(name)
  await page.getByRole('button', { name: 'Create' }).click()
  const secret = page.getByRole('textbox', { name: 'Your new app password' })
  await expect(secret).toHaveValue(/\S{10,}/)
  await page.getByRole('button', { name: 'Done' }).click()
  await expect(page.getByText(name)).toBeVisible()
  await page.reload()
  await expect(secret).toHaveCount(0)
  await page.getByRole('button', { name: `Revoke ${name}` }).click()
  await page.getByRole('group', { name: new RegExp(name) }).getByRole('button', { name: 'Revoke' }).click()
  await expect(page.getByText(name)).toHaveCount(0)
})

test('password change validates and succeeds', async ({ page, person }) => {
  await page.goto('/account/security')
  const card = page.getByRole('region', { name: 'Change password' })
  await card.getByLabel('Current password').fill('not my password')
  await card.getByLabel('New password').fill('a-brand-new-password')
  await card.getByLabel('Confirm password').fill('a-brand-new-password')
  await card.getByRole('button', { name: 'Change password' }).click()
  await expect(page.getByText(/not correct|incorrect|current password/i).first()).toBeVisible()
  await expect(card.getByLabel('New password')).toHaveValue('')
  await card.getByLabel('Current password').fill(person.password)
  await card.getByLabel('New password').fill(person.password)
  await card.getByLabel('Confirm password').fill(person.password)
  await card.getByRole('button', { name: 'Change password' }).click()
  await expect(page.locator('[data-sonner-toast]').filter({ hasText: 'Password changed' })).toBeVisible()
})

test('theme and language switches persist', async ({ page }) => {
  await page.goto('/account')
  await page.getByRole('radio', { name: 'Dark' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.reload()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.getByRole('button', { name: 'Language' }).first().click()
  await page.getByRole('menuitem', { name: 'Deutsch' }).click()
  await expect(page.getByRole('heading', { name: 'Persönliche Daten' })).toBeVisible()
  await expect(page.locator('html')).toHaveAttribute('lang', 'de')
  await page.reload()
  await expect(page.getByRole('heading', { name: 'Persönliche Daten' })).toBeVisible()
  await page.getByRole('radio', { name: 'Hell' }).click()
  await page.getByRole('button', { name: 'Sprache' }).first().click()
  await page.getByRole('menuitem', { name: 'English' }).click()
})
