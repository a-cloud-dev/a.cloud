import type { Page } from '@playwright/test'
import { SIGNED_OUT, expect, test } from './fixtures'
import { ADMIN } from './helpers'
import { CONFIRMATION_WINDOW_SECONDS, ageConfirmations } from './support/sessions'

test.use({ storageState: SIGNED_OUT })

async function freshSession(page: Page): Promise<void> {
  await page.goto('/login')
  await page.getByLabel('Username or email').fill(ADMIN.login)
  await page.getByLabel('Password', { exact: true }).fill(ADMIN.password)
  await page.getByRole('button', { name: 'Sign in', exact: true }).click()
  await expect(page).toHaveURL(/\/files/)
  await expect(page.getByRole('radiogroup', { name: 'Layout' })).toBeVisible()
  await page.goto('about:blank')
}

test('an old session is asked to confirm before an app password and before connecting an app', async ({ browser, cloud, request }) => {
  const apps = await (await browser.newContext()).newPage()
  const flow = await (await browser.newContext()).newPage()
  await freshSession(apps)
  await freshSession(flow)
  const age = () => ageConfirmations(cloud.databaseUrl, CONFIRMATION_WINDOW_SECONDS + 1)
  expect(age()).toBeGreaterThanOrEqual(2)
  await expect.poll(age, { intervals: [500] }).toBe(0)

  const started = await request.post('/index.php/login/v2', { headers: { 'User-Agent': 'Nextcloud-android' } })
  const login: { login: string; poll: { token: string; endpoint: string } } = await started.json()

  await flow.goto(login.login)
  await flow.getByRole('button', { name: 'Allow access' }).click()
  const flowDialog = flow.getByRole('dialog', { name: 'Confirm it is you' })
  await expect(flowDialog).toBeVisible()
  await expect(flow.getByText(/confirmation_required|Confirm it is you first/)).toHaveCount(0)
  await flowDialog.getByLabel('Current password').fill(ADMIN.password)
  await flowDialog.getByRole('button', { name: 'Confirm', exact: true }).click()
  await expect(flow).toHaveURL(/\/files/)
  const polled = await request.post(login.poll.endpoint, { form: { token: login.poll.token } })
  expect(polled.status()).toBe(200)

  await apps.goto('/account/apps')
  await apps.getByLabel('Name of the app or device').fill('Phone')
  await apps.getByRole('button', { name: 'Create' }).click()
  const appsDialog = apps.getByRole('dialog', { name: 'Confirm it is you' })
  await expect(appsDialog).toBeVisible()
  await appsDialog.getByLabel('Current password').fill('wrong password')
  await appsDialog.getByRole('button', { name: 'Confirm', exact: true }).click()
  await expect(appsDialog.getByRole('alert')).toBeVisible()
  await appsDialog.getByLabel('Current password').fill(ADMIN.password)
  await appsDialog.getByRole('button', { name: 'Confirm', exact: true }).click()
  await expect(apps.getByRole('textbox', { name: 'Your new app password' })).toBeVisible()
})
