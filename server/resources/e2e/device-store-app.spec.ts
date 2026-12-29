import type { Browser, Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { ADMIN, signIn, xsrf } from './helpers'
import { installProbe, openProbeShelf } from './support/probe'
import type { Shelf } from './support/shelf'

test.use({ actionTimeout: 30_000, world: 'device-store-app' })

let shelf: Shelf

test.beforeAll(async ({ browser, cloud }) => {
  test.setTimeout(900_000)
  shelf = await openProbeShelf()
  const page = await browser.newPage({ baseURL: cloud.url, storageState: cloud.admin })
  await signIn(page)
  await installProbe(page, shelf)
  await page.close()
})

test.afterAll(() => shelf.close())

test.beforeEach(async ({ page }) => {
  await page.context().clearCookies()
  await signIn(page)
})

const keeper = (page: Page) => page.frameLocator('iframe[title="Keeper"]')

async function says(page: Page, words: string): Promise<void> {
  await page.goto('/apps/page-probe/kept')
  await expect(keeper(page).getByRole('status')).toHaveText(words)
}

async function keepLine(page: Page, line: string): Promise<void> {
  await says(page, 'nothing yet')
  await keeper(page).getByRole('textbox', { name: 'Line' }).fill(line)
  await keeper(page).getByRole('button', { name: 'Keep' }).click()
  await expect(keeper(page).getByRole('status')).toHaveText(`kept ${line}`)
}

async function signOut(page: Page): Promise<void> {
  await page.getByRole('button', { name: new RegExp(ADMIN.name) }).first().click()
  await page.getByRole('menuitem', { name: 'Sign out' }).click()
}

const loseSession = (page: Page) => page.context().clearCookies({ name: /^(?!acloud_kept_)/ })

async function endOthers(page: Page): Promise<void> {
  await page.goto('/account/sessions')
  await page.getByRole('button', { name: 'End all other sessions' }).first().click()
  await page.getByRole('button', { name: 'End all other sessions' }).last().click()
  await expect(page.getByRole('button', { name: 'End all other sessions' }).first()).toBeDisabled()
}

async function elsewhere(browser: Browser, url: string, work: (page: Page) => Promise<void>): Promise<void> {
  const context = await browser.newContext({ baseURL: url, storageState: { cookies: [], origins: [] }, locale: 'en-US' })
  const page = await context.newPage()
  await signIn(page)
  await work(page)
  await context.close()
}

test('an app asks before the sign-out, and what it kept is gone after it', async ({ page }) => {
  await keepLine(page, 'fog at noon')
  await says(page, 'found fog at noon')

  await signOut(page)
  const question = page.getByRole('dialog', { name: 'Sign out of this browser?' })
  await expect(question.getByRole('listitem')).toHaveText('Page probe: The line you kept here is lost.')
  await question.getByRole('button', { name: 'Sign out anyway' }).click()
  await expect(page.getByLabel('Username or email')).toBeVisible()

  await signIn(page)
  await says(page, 'nothing yet')
})

test('ending an old sign-in on the account page keeps what an app kept, ending this one from elsewhere does not', async ({ page, browser, cloud }) => {
  await keepLine(page, 'low tide')
  await loseSession(page)
  await signIn(page)
  await says(page, 'found low tide')
  await endOthers(page)
  await says(page, 'found low tide')

  await elsewhere(browser, cloud.url, endOthers)
  await page.goto('/files')
  await expect(page.getByLabel('Username or email')).toBeVisible()
  await signIn(page)
  await says(page, 'nothing yet')
})

type AdminPage = { props: { app: { versions: { digest: string; isCurrent: boolean }[] } } }

async function permit(page: Page, granted: boolean): Promise<void> {
  const { props }: AdminPage = await page.evaluate(() => JSON.parse(document.querySelector('script[data-page="app"]')?.textContent ?? '{}'))
  const digest = props.app.versions.find(({ isCurrent }) => isCurrent)?.digest
  const data = { plugin: 'page-probe', digest, capability: 'acloud:device-store', granted }
  const answer = await page.request.put('/admin/plugins/components/grants', { headers: { 'x-xsrf-token': await xsrf(page), 'X-Inertia': 'true' }, data, maxRedirects: 0 })
  expect(answer.status(), await answer.text()).toBeLessThan(400)
}

async function openAdminPage(page: Page): Promise<void> {
  await page.goto('/admin/apps/page-probe')
  await expect(page.getByText('Keep data on the devices of people')).toBeVisible()
}

test('an app whose permission is withdrawn reaches no store, and finds its line when it is permitted again', async ({ page }) => {
  await keepLine(page, 'spring tide')
  await openAdminPage(page)
  await permit(page, false)
  await says(page, 'unavailable')
  await openAdminPage(page)
  await permit(page, true)
  await says(page, 'found spring tide')
})
