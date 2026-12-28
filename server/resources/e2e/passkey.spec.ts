import type { Page } from '@playwright/test'
import { SIGNED_OUT, expect, test } from './fixtures'
import { signIn } from './helpers'

test.use({ storageState: SIGNED_OUT })
test.skip(({ browserName }) => browserName === 'webkit', "The virtual passkey supplied by Playwright does not produce a valid WebKit assertion.")

async function signOut(page: Page): Promise<void> {
  await page.getByRole('button', { name: /Account of/ }).click()
  await page.getByRole('menuitem', { name: 'Sign out' }).click()
  await expect(page).toHaveURL(/\/login/)
}

test.describe.serial('passkeys in a real browser', () => {
  test('a passkey is registered, then signs in alone and as the second step, then is removed', async ({ page, person }) => {
    await page.context().credentials.install()
    await signIn(page, person.login, person.password)

    await page.goto('/account/security')
    const passkeys = page.getByRole('region', { name: 'Passkeys' })
    await passkeys.getByLabel('Name of the passkey').fill('Virtual key')
    await passkeys.getByRole('button', { name: 'Add a passkey' }).click()
    await expect(passkeys.getByText('Virtual key')).toBeVisible()
    expect(await page.context().credentials.get()).toHaveLength(1)

    await signOut(page)
    await page.getByLabel('Username or email').fill(person.login)
    await page.getByRole('button', { name: 'Continue with a passkey' }).click()
    await expect(page).toHaveURL(/\/files/, { timeout: 60_000 })

    await signOut(page)
    await page.getByLabel('Username or email').fill(person.login)
    await page.getByLabel('Password', { exact: true }).fill(person.password)
    await page.getByRole('button', { name: 'Sign in' }).click()
    await expect(page).toHaveURL(/\/login\/challenge/)
    await page.getByRole('button', { name: 'Use a passkey' }).click()
    await expect(page).toHaveURL(/\/files/, { timeout: 60_000 })

    await page.goto('/account/security')
    await passkeys.getByRole('button', { name: 'Remove Virtual key' }).click()
    await expect(passkeys.getByText('Virtual key')).toBeHidden()
  })
})
