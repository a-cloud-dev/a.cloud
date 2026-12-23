import { expect, test, type CDPSession, type Page } from '@playwright/test'
import { ADMIN, signIn } from './helpers'

test.skip(process.env.E2E_REAL !== '1', 'needs the real server')

async function virtualAuthenticator(page: Page): Promise<{ client: CDPSession; id: string }> {
  const client = await page.context().newCDPSession(page)
  await client.send('WebAuthn.enable')
  const added = await client.send('WebAuthn.addVirtualAuthenticator', {
    options: {
      protocol: 'ctap2',
      transport: 'internal',
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  })
  return { client, id: added.authenticatorId }
}

async function signOut(page: Page): Promise<void> {
  await page.getByRole('button', { name: /Account of/ }).click()
  await page.getByRole('menuitem', { name: 'Sign out' }).click()
  await expect(page).toHaveURL(/\/login/)
}

test.describe.serial('passkeys in a real browser', () => {
  test('a passkey is registered, then signs in alone and as the second step, then is removed', async ({ page }) => {
    const { client, id } = await virtualAuthenticator(page)
    await signIn(page)

    await page.goto('/account/security')
    const passkeys = page.getByRole('region', { name: 'Passkeys' })
    await passkeys.getByLabel('Name of the passkey').fill('Virtual key')
    await passkeys.getByRole('button', { name: 'Add a passkey' }).click()
    await expect(passkeys.getByText('Virtual key')).toBeVisible()
    const stored = await client.send('WebAuthn.getCredentials', { authenticatorId: id })
    expect(stored.credentials).toHaveLength(1)

    await signOut(page)
    await page.getByLabel('Username or email').fill(ADMIN.login)
    await page.getByRole('button', { name: 'Continue with a passkey' }).click()
    await expect(page).toHaveURL(/\/files/, { timeout: 60_000 })

    await signOut(page)
    await page.getByLabel('Username or email').fill(ADMIN.login)
    await page.getByLabel('Password', { exact: true }).fill(ADMIN.password)
    await page.getByRole('button', { name: 'Sign in' }).click()
    await expect(page).toHaveURL(/\/login\/challenge/)
    await page.getByRole('button', { name: 'Use a passkey' }).click()
    await expect(page).toHaveURL(/\/files/, { timeout: 60_000 })

    await page.goto('/account/security')
    await passkeys.getByRole('button', { name: 'Remove Virtual key' }).click()
    await expect(passkeys.getByText('Virtual key')).toBeHidden()
  })
})
