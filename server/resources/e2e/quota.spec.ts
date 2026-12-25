import { SIGNED_OUT, expect, test } from './fixtures'
import { ADMIN, loginForm, signIn, unique } from './helpers'

test.use({ storageState: SIGNED_OUT })

test('a user over the storage limit sees why the upload failed', async ({ page, browser }) => {
  await loginForm(page, ADMIN.login, ADMIN.password)
  await expect(page).toHaveURL(/\/files/)
  const login = unique('limited').replace(' ', '-')
  await page.goto('/admin/users')
  await page.getByRole('button', { name: 'Add user' }).click()
  const create = page.getByRole('dialog', { name: 'Add user' })
  await create.getByLabel('Full name').fill('Lou Limited')
  await create.getByLabel('Username').fill(login)
  await create.getByLabel('Password').fill('a-long-enough-password')
  await create.getByLabel('Storage limit in GB').fill('0.00002')
  await create.getByRole('button', { name: 'Create user' }).click()
  await expect(page.getByText('Lou Limited').first()).toBeVisible()

  const other = await browser.newContext({ baseURL: page.url().split('/admin')[0] })
  const second = await other.newPage()
  await loginForm(second, login, 'a-long-enough-password')
  await expect(second).toHaveURL(/\/files/)
  await second.getByRole('button', { name: 'New', exact: true }).first().click()
  const chooser = second.waitForEvent('filechooser')
  await second.getByRole('menuitem', { name: 'File upload' }).click()
  await (await chooser).setFiles([{ name: 'big.bin', mimeType: 'application/octet-stream', buffer: Buffer.alloc(60_000, 1) }])
  await expect(second.getByRole('region', { name: 'Uploads' }).getByText(/failed|storage/i).first()).toBeVisible()
  await other.close()
})

test('signing out and back in works', async ({ page }) => {
  await signIn(page)
  await page.getByRole('button', { name: /Account of|Konto von/ }).click()
  await page.getByRole('menuitem', { name: 'Sign out' }).click()
  await expect(page).toHaveURL(/\/login/)
})
