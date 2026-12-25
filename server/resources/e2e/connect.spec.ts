import { SIGNED_OUT, expect, test } from './fixtures'
import { signIn } from './helpers'

test.use({ storageState: SIGNED_OUT })

test('connecting an app in the browser hands the client its app password', async ({ page, request }) => {
  await signIn(page)
  const started = await request.post('/index.php/login/v2', { headers: { 'User-Agent': 'Nextcloud-android' } })
  expect(started.ok()).toBe(true)
  const flow: { poll: { token: string; endpoint: string }; login: string } = await started.json()

  await page.goto(flow.login)
  await expect(page.getByRole('heading', { name: 'Connect an app' })).toBeVisible()
  await expect(page.getByText('Nextcloud-android').first()).toBeVisible()
  await page.getByRole('button', { name: 'Allow access' }).click()
  await expect(page).toHaveURL(/\/files/)
  await expect(page.locator('[data-sonner-toast]').filter({ hasText: 'Nextcloud-android' })).toBeVisible()

  const polled = await request.post(flow.poll.endpoint, { form: { token: flow.poll.token } })
  expect(polled.status()).toBe(200)
  const body: { appPassword: string; loginName: string } = await polled.json()
  expect(body.appPassword.length).toBeGreaterThan(10)
  expect(body.loginName).toBe('admin')
})

test('an unknown connection link is a not-found page, not a crash', async ({ page }) => {
  await signIn(page)
  const response = await page.goto('/login/flow/does-not-exist')
  expect(response?.status()).toBe(404)
})
