import type { Page, Request } from '@playwright/test'
import { expect, test } from './fixtures'
import { putFile, rootFolderId } from './helpers'

const QUIET_MS = 1500
const STREAM = '/news/stream'

type Way = { name: string; url: string; away: string; back?: string }

const WAYS: readonly Way[] = [
  { name: 'home', url: '/home', away: '/files' },
  { name: 'files', url: '/files', away: '/files/starred', back: '/files' },
  { name: 'starred', url: '/files/starred', away: '/files', back: '/files/starred' },
  { name: 'profile', url: '/account', away: '/account/security', back: '/account' },
  { name: 'security', url: '/account/security', away: '/account', back: '/account/security' },
  { name: 'admin users', url: '/admin/users', away: '/admin/groups', back: '/admin/users' },
  { name: 'admin groups', url: '/admin/groups', away: '/admin/users', back: '/admin/groups' },
]

function watch(page: Page) {
  const seen: Request[] = []
  const open = new Set<Request>()
  let last = Date.now()
  page.on('request', (request) => {
    seen.push(request)
    last = Date.now()
    if (!request.url().includes(STREAM)) open.add(request)
  })
  const done = (request: Request) => {
    open.delete(request)
    last = Date.now()
  }
  page.on('requestfinished', done)
  page.on('requestfailed', done)
  return async (act: () => Promise<unknown>) => {
    seen.length = 0
    last = Date.now()
    await act()
    await expect.poll(() => open.size === 0 && Date.now() - last >= QUIET_MS, { timeout: 60_000 }).toBe(true)
    const sizes = await Promise.all(seen.filter((request) => !request.url().includes(STREAM)).map((request) => request.sizes().catch(() => null)))
    const bytes = sizes.reduce((sum, size) => sum + (size ? size.responseBodySize + size.responseHeadersSize : 0), 0)
    return { requests: seen.length, bytes, paths: seen.map((request) => `${request.method()} ${new URL(request.url()).pathname}`) }
  }
}

const link = (page: Page, href: string) => page.locator(`a[href="${href}"]:visible`).first()

test('requests and bytes of the main pages, first and later visit', async ({ browser, cloud }) => {
  test.setTimeout(600_000)
  const prepare = await browser.newContext({ baseURL: cloud.url, storageState: cloud.admin })
  const seed = await prepare.newPage()
  const root = await rootFolderId(seed)
  for (let index = 0; index < 20; index++) await putFile(seed, root, `note-${index}.txt`, `note ${index}`)
  await prepare.close()

  for (const way of WAYS) {
    const context = await browser.newContext({ baseURL: cloud.url, storageState: cloud.admin, locale: 'en-US' })
    const page = await context.newPage()
    const measure = watch(page)
    const first = await measure(() => page.goto(way.url))
    const away = await measure(() => link(page, way.away).click({ timeout: 30_000 }))
    const later = way.back === undefined ? away : await measure(() => link(page, way.back ?? '').click({ timeout: 30_000 }))
    console.log(`MEASURE ${way.name} first ${first.requests} requests ${first.bytes} bytes; later ${later.requests} requests ${later.bytes} bytes; ${later.paths.join(', ')}`)
    await context.close()
  }
})
