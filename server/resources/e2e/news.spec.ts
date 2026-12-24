import { createServer, type Server, type ServerResponse } from 'node:http'
import type { ChildProcess } from 'node:child_process'
import { expect, test, type Page } from '@playwright/test'
import { GALLERY, startGallery, stopGallery } from './support/gallery'

const WINDOWS = 7

test.use({ storageState: { cookies: [], origins: [] }, baseURL: GALLERY })

let gallery: ChildProcess | null = null

test.beforeAll(async () => {
  gallery = await startGallery()
})

test.afterAll(() => stopGallery(gallery))

async function site(behind: string) {
  const streams = new Set<ServerResponse>()
  const server: Server = createServer((request, response) => {
    if (request.url === '/news/stream') {
      response.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-cache' })
      response.write('event: hello\ndata: 1\n\n')
      streams.add(response)
      response.on('close', () => streams.delete(response))
      return
    }
    void fetch(new URL(request.url ?? '/', behind)).then(async (found) => {
      response.writeHead(found.status, { 'content-type': found.headers.get('content-type') ?? 'text/plain' })
      response.end(Buffer.from(await found.arrayBuffer()))
    })
  })
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done))
  const address = server.address()
  return {
    origin: `http://127.0.0.1:${typeof address === 'object' ? address?.port : 0}`,
    open: () => streams.size,
    push: () => streams.forEach((stream) => stream.write('event: news\ndata: 1\n\n')),
    close: () => {
      server.closeAllConnections()
      server.close()
    },
  }
}

const heard = (page: Page) => page.evaluate(() => Number(document.documentElement.dataset.heard ?? 0))

test('7 windows of one browser share one news stream and all load', async ({ context, page }) => {
  const served = await site(GALLERY)
  try {
    const pages = [page]
    while (pages.length < WINDOWS) pages.push(await context.newPage())
    for (const tab of pages) {
      await tab.goto(`${served.origin}/arrivals.html?news`)
      await expect(tab.getByRole('heading', { name: 'Harbour plan' })).toBeVisible()
    }
    await expect.poll(served.open).toBe(1)

    const before = await Promise.all(pages.map(heard))
    served.push()
    for (const [index, tab] of pages.entries()) await expect.poll(() => heard(tab), { timeout: 1_000 }).toBeGreaterThan(before[index] ?? 0)

    await page.close()
    await expect.poll(served.open).toBe(1)
    const rest = pages.slice(1)
    const after = await Promise.all(rest.map(heard))
    served.push()
    for (const [index, tab] of rest.entries()) await expect.poll(() => heard(tab), { timeout: 2_000 }).toBeGreaterThan(after[index] ?? 0)
  } finally {
    served.close()
  }
})
