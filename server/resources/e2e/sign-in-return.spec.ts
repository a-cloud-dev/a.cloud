import type { BrowserContext, Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { ADMIN, signIn, xsrf } from './helpers'

test.use({ world: 'sign-in-return' })

const STREAM = '/news/stream'
const FRAMED = '/files/home'

async function endSignIn(page: Page) {
  const ended = await page.request.post('/logout', { headers: { 'x-xsrf-token': await xsrf(page) }, maxRedirects: 0 })
  expect(ended.status()).toBeLessThan(400)
}

const openStream = (page: Page) =>
  page.evaluate(
    (address) =>
      new Promise<void>((refused) => {
        const stream = new EventSource(address)
        stream.addEventListener('error', () => {
          stream.close()
          refused()
        })
      }),
    STREAM,
  )

const openFrame = (page: Page) =>
  page.evaluate(
    (address) =>
      new Promise<void>((loaded) => {
        const frame = document.createElement('iframe')
        frame.addEventListener('load', () => loaded())
        frame.src = address
        document.body.append(frame)
      }),
    FRAMED,
  )

async function expectSignInLeadsBack(page: Page, context: BrowserContext, asked: (page: Page) => Promise<void>) {
  await signIn(page)
  await endSignIn(page)
  await page.goto('/login', { waitUntil: 'networkidle' })
  const tab = await context.newPage()
  await tab.goto('/account')
  await expect(tab).toHaveURL(/\/login$/)

  await asked(page)
  await tab.getByLabel('Username or email').fill(ADMIN.login)
  await tab.getByLabel('Password', { exact: true }).fill(ADMIN.password)
  await tab.getByRole('button', { name: 'Sign in', exact: true }).click()

  await expect(tab).toHaveURL(/\/account$/)
}

test('the news stream of another tab does not change where the sign-in leads', ({ page, context }) => expectSignInLeadsBack(page, context, openStream))

test('a frame of another tab does not change where the sign-in leads', ({ page, context }) => expectSignInLeadsBack(page, context, openFrame))
