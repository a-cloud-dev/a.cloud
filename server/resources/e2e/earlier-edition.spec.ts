import { existsSync } from 'node:fs'
import { resolve } from 'node:path'
import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { signIn, xsrf } from './helpers'
import { PROBE_PACKAGE } from './support/probe'
import { install, openShelf, type Shelf } from './support/shelf'

test.use({ actionTimeout: 30_000, world: 'earlier-edition' })

const BUNDLE = resolve(import.meta.dirname, '../../public/build/plugin-fixtures/editions.js')
const APART_MS = 2000

type Offer = { registryId: string; sha256: string; revision: number; turnsOn: boolean; permissions: { permission: unknown }[]; connections: { edge: unknown }[]; subscriptions: { isAvailable: boolean; subscription: unknown }[] }
type StorePage = { props: { app: { offer: Offer } } }

let shelf: Shelf

test.beforeAll(async () => {
  test.setTimeout(900_000)
  for (const built of [PROBE_PACKAGE, BUNDLE]) if (!existsSync(built)) throw new Error(`${built} is missing: pnpm build:probe && pnpm build:plugins`)
  shelf = await openShelf('Editions', 'component_http::surface::writes', { ACLOUD_PAGE_PACKAGE: PROBE_PACKAGE, ACLOUD_PAGE_BUNDLE: BUNDLE })
  shelf.turnTo('0.1.0')
})

test.afterAll(() => shelf.close())

async function update(page: Page, edition: string) {
  shelf.turnTo(edition)
  const headers = { 'x-xsrf-token': await xsrf(page), accept: 'application/json' }
  const synced = await page.request.post(`/admin/store/registries/${shelf.name.toLowerCase().replaceAll(' ', '-')}/sync`, { headers, data: {} })
  expect(synced.status(), await synced.text()).toBe(200)
  const html = await (await page.request.get('/store/apps/page-probe?install=true')).text()
  const { props }: StorePage = JSON.parse(/<script data-page="app"[^>]*>([\s\S]*?)<\/script>/.exec(html)?.[1] ?? '{}')
  const { offer } = props.app
  const data = {
    registryId: offer.registryId,
    sha256: offer.sha256,
    expectedRevision: offer.revision,
    permissions: offer.permissions.map(({ permission }) => permission),
    connections: offer.connections.map(({ edge }) => edge),
    choices: [],
    subscriptions: offer.subscriptions.filter(({ isAvailable }) => isAvailable).map(({ subscription }) => subscription),
    turnOn: offer.turnsOn,
  }
  const taken = await page.request.post('/store/apps/page-probe/install', { headers, data, maxRedirects: 0 })
  expect(taken.status(), await taken.text()).toBe(302)
}

test('a page two updates back gets the surfaces and files it asks for only then, and takes the newest edition when it may', async ({ page }) => {
  test.setTimeout(600_000)
  await signIn(page)
  await shelf.add(page)
  await shelf.trust(page)
  await install(page, 'page-probe')
  await page.goto('/apps/page-probe')
  const stopped = page.getByText('This app page stopped')
  const more = page.frameLocator('iframe[title="First sheet"]')
  await expect(more.getByRole('button', { name: 'Ask for more' })).toBeVisible()

  await update(page, '0.2.0')
  const secondAt = Date.now()
  await page.waitForTimeout(APART_MS)
  await update(page, '0.3.0')
  test.info().annotations.push({ type: 'apart', description: `${Date.now() - secondAt} ms` })

  await expect(page.getByText('Edition 0.1.0')).toBeVisible()
  await more.getByRole('button', { name: 'Ask for more' }).click()
  await expect(more.getByText('more of 0.1.0')).toBeVisible()
  await page.getByRole('button', { name: 'Open the second sheet' }).click()
  await expect(page.frameLocator('iframe[title="Second sheet"]').getByText('The second sheet of 0.1.0')).toBeVisible()
  await expect(stopped).toHaveCount(0)

  await page.getByRole('button', { name: 'Keep the log' }).click()
  await page.reload()
  await expect(page.getByText('Edition 0.3.0')).toBeVisible()
  await expect(stopped).toHaveCount(0)
})
