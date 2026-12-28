import type { Page } from '@playwright/test'
import { SIGNED_OUT, expect, test } from './fixtures'
import { signIn, unique, type Person, endSignIn } from './helpers'

test.use({ storageState: SIGNED_OUT })

test.beforeEach(async ({ page, person }) => {
  await signIn(page, person.login, person.password)
})

test('app passwords: the secret is shown once and can be revoked', async ({ page }) => {
  await page.goto('/account/apps')
  const name = unique('Laptop')
  await page.getByLabel('Name of the app or device').fill(name)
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

test('a phone is connected with a code to scan', async ({ page }) => {
  await page.goto('/account/apps')
  await page.getByRole('button', { name: 'Show the code' }).click()
  await expect(page.getByRole('img', { name: 'QR code that signs your phone in' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Revoke Phone' })).toBeVisible()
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
  const saved = page.waitForResponse((response) => response.url().endsWith('/account/theme'))
  await page.getByRole('radio', { name: 'Dark' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await saved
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

async function signInOnANewTab(page: Page, person: Person) {
  const notice = page.locator('[data-sonner-toast]').filter({ hasText: 'You are signed out' })
  const [opened] = await Promise.all([page.context().waitForEvent('page'), notice.getByRole('button', { name: 'Sign in' }).click()])
  await opened.getByLabel('Username or email').fill(person.login)
  await opened.getByLabel('Password', { exact: true }).fill(person.password)
  await opened.getByRole('button', { name: 'Sign in', exact: true }).click()
  await expect(opened).toHaveURL(new RegExp(new URL(page.url()).pathname))
  await opened.close()
}

test('a page whose sign-in was ended on another device leads to the sign-in and back, and keeps what was typed', async ({ page, person, browser, cloud }) => {
  const other = await browser.newContext({ baseURL: cloud.url, storageState: SIGNED_OUT, locale: 'en-US' })
  const there = await other.newPage()
  const endAllOthers = async () => {
    await signIn(there, person.login, person.password)
    await there.goto('/account/sessions')
    const answered = there.waitForResponse((response) => response.request().method() === 'DELETE' && response.url().endsWith('/account/sessions'))
    await there.getByRole('button', { name: 'End all other sessions' }).click()
    await there.getByRole('group', { name: 'End all other sessions?' }).getByRole('button', { name: 'End all other sessions' }).click()
    expect((await answered).status()).toBeLessThan(400)
  }
  await page.goto('/account')
  await endAllOthers()

  await page.getByRole('link', { name: 'Security' }).first().click()
  await expect(page).toHaveURL(/\/login$/)
  await expect(page.getByRole('button', { name: 'Sign in', exact: true })).toBeVisible()
  await page.getByLabel('Username or email').fill(person.login)
  await page.getByLabel('Password', { exact: true }).fill(person.password)
  await page.getByRole('button', { name: 'Sign in', exact: true }).click()
  await expect(page).toHaveURL(/\/account\/security$/)

  await page.goto('/account/apps')
  await page.getByLabel('Name of the app or device').fill('Laptop')
  await endAllOthers()
  await page.getByRole('button', { name: 'Create' }).click()
  await expect(page.getByRole('alert').filter({ hasText: 'You are signed out.' })).toBeVisible()
  await expect(page.getByLabel('Name of the app or device')).toHaveValue('Laptop')
  await signInOnANewTab(page, person)
  await page.getByRole('button', { name: 'Create' }).click()
  await expect(page.getByText('Something went wrong')).toHaveCount(0)
  await expect(page.getByText('Your new app password').first()).toBeVisible()
  await other.close()
})

test('a form sent after the sign-in ended says so, keeps what was typed and is saved after a new sign-in', async ({ page, person }) => {
  await page.context().clearCookies()
  await signIn(page, person.login, person.password)
  await page.goto('/account')
  await page.getByLabel('Full name').fill('Pia Newname')
  await endSignIn(page)

  await page.getByRole('button', { name: 'Save' }).click()
  await signInOnANewTab(page, person)
  await expect(page).toHaveURL(/\/account$/)
  await expect(page.getByText('Something went wrong')).toHaveCount(0)
  await expect(page.getByLabel('Full name')).toHaveValue('Pia Newname')

  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.locator('[data-sonner-toast]').filter({ hasText: 'saved' })).toBeVisible()
})

test.describe('in another time zone', () => {
  test.use({ timezoneId: 'Asia/Tokyo' })

  test('the time zone of the browser is kept once and stays as chosen by hand', async ({ page }) => {
    const told: string[] = []
    page.on('request', (request) => void (request.url().endsWith('/account/time-zone') && told.push(request.method())))
    await page.goto('/account')
    const zone = page.getByRole('button', { name: /^Time zone/ })
    await expect(zone).toContainText('Asia/Tokyo')
    told.length = 0
    await zone.click()
    await page.getByRole('menuitem', { name: 'Europe/Berlin' }).click()
    await page.getByRole('button', { name: 'Save' }).first().click()
    await expect(page.locator('[data-sonner-toast]')).toHaveCount(1)
    await page.goto('/files')
    await page.goto('/account')
    await expect(zone).toContainText('Europe/Berlin')
    expect(told).toEqual([])
  })
})
