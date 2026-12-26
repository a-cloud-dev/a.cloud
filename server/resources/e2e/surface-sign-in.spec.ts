import type { FrameLocator, Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { ADMIN, signIn, xsrf } from './helpers'
import { installProbe, openEditions } from './support/probe'
import type { Shelf } from './support/shelf'

test.use({ actionTimeout: 30_000, world: 'surface-sign-in' })

const WORDS = 'fog at the pier until noon'

let shelf: Shelf

test.beforeAll(async ({ browser, cloud }) => {
  test.setTimeout(900_000)
  shelf = await openEditions('Sign-in')
  const page = await browser.newPage({ baseURL: cloud.url, storageState: cloud.admin })
  await signIn(page)
  await installProbe(page, shelf)
  await page.close()
})

test.afterAll(() => shelf.close())

const sheet = (page: Page, name: string): FrameLocator => page.frameLocator(`iframe[title="${name}"]`)
const words = (page: Page) => sheet(page, 'First sheet').getByRole('textbox', { name: 'Words' })

async function openLog(page: Page) {
  await signIn(page)
  await page.goto('/apps/page-probe')
  await words(page).fill(WORDS)
}

async function endSignIn(page: Page) {
  const ended = await page.request.post('/logout', { headers: { 'x-xsrf-token': await xsrf(page) }, maxRedirects: 0 })
  expect(ended.status()).toBeLessThan(400)
}

async function fillSignIn(page: Page) {
  await page.getByLabel('Username or email').fill(ADMIN.login)
  await page.getByLabel('Password', { exact: true }).fill(ADMIN.password)
  await page.getByRole('button', { name: 'Sign in', exact: true }).click()
}

const openSecond = (page: Page) => page.getByRole('button', { name: 'Open the second sheet' }).click()

test('a surface opened after the sign-in ended leads to the sign-in and back to the page', async ({ page }) => {
  await openLog(page)
  await page.getByRole('button', { name: 'Keep the log' }).click()
  await endSignIn(page)

  await openSecond(page)
  await expect(page).toHaveURL(/\/login$/)
  await fillSignIn(page)

  await expect(page).toHaveURL(/\/apps\/page-probe$/)
  await page.waitForLoadState()
  await openSecond(page)
  await expect(sheet(page, 'Second sheet').getByText('The second sheet of 0.1.0')).toBeVisible()
})

test('a page with unsaved words stays, says that the sign-in ended and shows the surface after a new one', async ({ page, context }) => {
  await openLog(page)
  await endSignIn(page)

  await openSecond(page)
  const notice = page.getByRole('alert').filter({ hasText: 'You are signed out' })
  await expect(notice).toBeVisible()
  await expect(words(page)).toHaveValue(WORDS)

  const opened = context.waitForEvent('page')
  await notice.getByRole('link', { name: 'Sign in' }).click()
  const tab = await opened
  await fillSignIn(tab)
  await expect(tab).toHaveURL(/\/apps\/page-probe$/)
  await expect(words(tab)).toBeVisible()
  await tab.close()

  await notice.getByRole('button', { name: 'Load again' }).click()
  await expect(sheet(page, 'Second sheet').getByText('The second sheet of 0.1.0')).toBeVisible()
  await expect(words(page)).toHaveValue(WORDS)
})

test('a page with unsaved words never loads itself after the sign-in ended', async ({ page }) => {
  await openLog(page)
  const refused = page.waitForResponse((response) => response.request().headers()['x-page-reload'] !== undefined && response.url().endsWith('/apps/page-probe') && response.status() === 401)
  await endSignIn(page)

  await refused
  await expect(page.getByText('You are signed out')).toBeVisible()
  await expect(page).toHaveURL(/\/apps\/page-probe$/)
  await expect(words(page)).toHaveValue(WORDS)
})

test('a surface gets a font, a worker and an engine it asks for later, also after the sign-in ended', async ({ page }) => {
  await openLog(page)
  const first = sheet(page, 'First sheet')
  const rest = first.getByText('font, worker of 0.1.0, engine')
  await first.getByRole('button', { name: 'Load the rest' }).click()
  await expect(rest).toBeVisible()

  await page.goto('/apps/page-probe')
  await expect(words(page)).toBeVisible()
  await endSignIn(page)
  await first.getByRole('button', { name: 'Load the rest' }).click()
  await expect(rest).toBeVisible()
})

test('a surface whose files are gone offers to reload the page and asks before words are lost', async ({ page }) => {
  const document = /\/plugin-surface\/.*\/second$/
  await openLog(page)
  await page.getByRole('button', { name: 'Keep the log' }).click()
  await page.route(document, (route) => route.fulfill({ status: 404 }))
  await openSecond(page)
  const reload = page.getByRole('alert').filter({ hasText: 'This app was updated' }).getByRole('button', { name: 'Reload the page' })
  await words(page).press('End')
  await words(page).pressSequentially('.')

  const asked = page.waitForEvent('dialog')
  const pressed = reload.click({ noWaitAfter: true })
  const question = await asked
  expect(question.type()).toBe('beforeunload')
  await question.dismiss()
  await pressed
  await expect(words(page)).toHaveValue(`${WORDS}.`)
})
