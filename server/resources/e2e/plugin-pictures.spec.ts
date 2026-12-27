import type { Page } from '@playwright/test'
import { SIGNED_OUT, expect, test } from './fixtures'
import { putFile, rootFolderId, signIn, xsrf } from './helpers'
import { installProbe, openProbeShelf } from './support/probe'
import type { Shelf } from './support/shelf'

test.use({ actionTimeout: 30_000, world: 'plugin-pictures' })

let shelf: Shelf

test.beforeAll(async () => {
  test.setTimeout(600_000)
  shelf = await openProbeShelf()
})

test.afterAll(() => shelf.close())

async function harbour(page: Page): Promise<{ id: number; etag: string }> {
  const root = await rootFolderId(page)
  await putFile(page, root, 'harbour.txt', 'Pier 4 opens at noon\n'.repeat(30))
  const listing = await page.request.get(`/files/folders/${root}/children`, { headers: { Accept: 'application/json', 'X-XSRF-TOKEN': await xsrf(page) } })
  const { entries }: { entries: { id: number; name: string; etag: string }[] } = await listing.json()
  const found = entries.find(({ name }) => name === 'harbour.txt')
  if (!found) throw new Error('the file is not in the folder')
  return found
}

const answerFor = (page: Page, id: number) => page.waitForResponse((response) => new URL(response.url()).pathname === `/files/${id}/thumbnail`)

test('an app shows the picture of a file, and only its icon to whoever may not see the file', async ({ page, browser, cloud, person }) => {
  test.setTimeout(600_000)
  await signIn(page)
  const { id, etag } = await harbour(page)
  await installProbe(page, shelf)

  const drawn = answerFor(page, id)
  await page.goto(`/apps/page-probe/pictured/${id}/${etag}`)
  expect((await drawn).status()).toBe(200)
  const picture = page.getByRole('list', { name: 'Recent' }).locator('[data-slot="thumbnail"]')
  await expect.poll(() => picture.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(100)
  await page.screenshot({ path: test.info().outputPath('seen.png') })

  const context = await browser.newContext({ baseURL: cloud.url, storageState: SIGNED_OUT })
  const other = await context.newPage()
  await signIn(other, person.login, person.password)
  const faults: string[] = []
  const toldApp: string[] = []
  other.on('pageerror', (error) => faults.push(error.message))
  other.on('request', (request) => {
    if (request.method() !== 'GET' && request.url().includes('/apps/page-probe')) toldApp.push(request.url())
  })
  const refused = answerFor(other, id)
  await other.goto(`/apps/page-probe/pictured/${id}/${etag}`)
  expect((await refused).status()).toBe(404)
  const tiles = other.getByRole('list', { name: 'Recent' })
  await expect(tiles.getByText('Harbour')).toBeVisible()
  await expect(tiles.locator('[data-slot="file-picture"] [data-kind="text"]')).toBeVisible()
  await expect(tiles.locator('[data-slot="thumbnail"]')).toHaveCount(0)
  expect([faults, toldApp]).toEqual([[], []])
  await other.screenshot({ path: test.info().outputPath('refused.png') })
  await context.close()
})
