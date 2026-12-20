import { generateKeyPairSync, sign } from 'node:crypto'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { putFile, rootFolderId, signIn, unique } from './helpers'

const PACKAGE = process.env.E2E_DESIGN_LIVE_PACKAGE
const PASSWORD = 'long-design-test-password'
const MIME = 'application/vnd.figcraft+zip'
const BLANK = 'tests/fixtures/design/blank.figcraft'

async function xsrf(page: Page) {
  const token = (await page.context().cookies()).find((cookie) => cookie.name === 'XSRF-TOKEN')
  if (!token) throw new Error('test session has no XSRF token')
  return decodeURIComponent(token.value)
}

async function headers(page: Page) {
  return { Accept: 'application/json', 'X-XSRF-TOKEN': await xsrf(page) }
}

async function installDesign(page: Page, path: string) {
  const archive = readFileSync(path)
  const { privateKey, publicKey } = generateKeyPairSync('ed25519')
  const jwk = publicKey.export({ format: 'jwk' })
  if (!jwk.x) throw new Error('test signing key export failed')
  const key = Buffer.from(jwk.x, 'base64url').toString('hex')
  const signature = sign(null, archive, privateKey).toString('hex')
  const uploaded = await page.request.post('/admin/store/upload', {
    data: archive,
    headers: {
      ...(await headers(page)), 'Content-Type': 'application/octet-stream',
      'X-Acloud-Public-Key': key, 'X-Acloud-Signature': signature,
    },
  })
  expect(uploaded.ok(), await uploaded.text()).toBe(true)
}

async function createPeer(page: Page) {
  const login = unique('designer').replace(' ', '-')
  const created = await page.request.post('/admin/users', {
    data: { username: login, displayName: 'Design Teammate', email: null, password: PASSWORD, isAdmin: false, quotaBytes: null },
    headers: await headers(page), maxRedirects: 0,
  })
  expect(created.status()).toBeLessThan(400)
  const response = await page.request.get(`/share-targets?q=${encodeURIComponent(login)}`, { headers: await headers(page) })
  const results: { people: { id: number; username: string }[] } = await response.json()
  const peer = results.people.find((person) => person.username === login)
  if (!peer) throw new Error('a second test user must exist')
  return { ...peer, login }
}

async function open(page: Page, id: number) {
  await page.goto(`/files/${id}/edit/design`)
  await expect(page.getByText('Connected to Drive', { exact: true })).toBeVisible({ timeout: 90_000 })
  await expect(page.getByRole('region', { name: 'Design canvas' })).toBeVisible()
  await expect(page.locator('iframe')).toHaveCount(0)
}

function observeDesignFrames(page: Page, file: number) {
  const events = { sockets: 0, sent: 0, received: 0, errors: 0, closed: 0 }
  page.on('websocket', (socket) => {
    if (new URL(socket.url()).pathname !== `/files/${file}/design-live`) return
    events.sockets += 1
    socket.on('framesent', () => { events.sent += 1 })
    socket.on('framereceived', () => { events.received += 1 })
    socket.on('socketerror', () => { events.errors += 1 })
    socket.on('close', () => { events.closed += 1 })
  })
  return () => ({ ...events })
}

async function peerMarkerCount(page: Page) {
  if (page.isClosed()) return 0
  return page.locator('[data-canvas-peer]').count().catch(() => 0)
}

function layers(page: Page, name: string) {
  return page.getByRole('treeitem', { name: new RegExp(name) })
}

async function addLayer(page: Page, name: string, horizontal: number) {
  const canvas = page.getByRole('region', { name: 'Design canvas' })
  await canvas.focus()
  await page.keyboard.press('r')
  const box = await canvas.boundingBox()
  if (!box || box.width < 300) throw new Error('test canvas is too small')
  const x = box.x + box.width * horizontal
  const y = box.y + box.height * 0.3
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x + 70, y + 50, { steps: 4 })
  await page.mouse.up()
  const input = page.getByRole('textbox', { name: 'Layer name' })
  await expect(input).toBeEditable()
  await input.fill(name)
  await input.press('Enter')
  await expect(layers(page, name)).toBeVisible()
}

async function archiveDocument(page: Page, id: number) {
  const response = await page.request.get(`/files/${id}/content`)
  expect(response.ok()).toBe(true)
  const dir = mkdtempSync(join(tmpdir(), 'design-e2e-'))
  try {
    const path = join(dir, 'design.figcraft')
    writeFileSync(path, await response.body())
    return execFileSync('unzip', ['-p', path, 'document.json'], { encoding: 'utf8' })
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

test('two actual Design clients persist concurrent edits to Drive and reload; revoked access cannot reconnect', async ({ browser, page, baseURL }) => {
  test.skip(process.env.E2E_REAL !== '1' || !PACKAGE, 'Requires the real app, a running FigCraft authority, and E2E_DESIGN_LIVE_PACKAGE')
  if (!PACKAGE) return
  test.setTimeout(300_000)
  await signIn(page)
  await installDesign(page, PACKAGE)
  const parent = await rootFolderId(page)
  const name = `${unique('Collaborative Design')}.figcraft`
  await putFile(page, parent, name, readFileSync(BLANK), MIME)
  const listing = await page.request.get(`/files/folders/${parent}/children`, { headers: await headers(page) })
  const { entries }: { entries: { id: number; name: string }[] } = await listing.json()
  const id = entries.find((entry) => entry.name === name)?.id
  if (!id) throw new Error('uploaded test design is missing')
  const peer = await createPeer(page)
  const shared = await page.request.post(`/files/${id}/shares`, {
    data: { grantee: { kind: 'user', id: peer.id }, role: 'editor', expiresAt: null, password: null },
    headers: await headers(page),
  })
  expect(shared.status(), await shared.text()).toBe(201)
  const share: { id: number } = await shared.json()
  const context = await browser.newContext({ baseURL, locale: 'en-US', viewport: { width: 1440, height: 900 } })
  try {
    const second = await context.newPage()
    await signIn(second, peer.login, PASSWORD)
    const ownerFrames = observeDesignFrames(page, id)
    const teammateFrames = observeDesignFrames(second, id)
    await Promise.all([open(page, id), open(second, id)])
    const canvas = second.getByRole('region', { name: 'Design canvas' })
    await canvas.evaluate((element) => {
      element.setAttribute('data-e2e-primary-moves', '0')
      element.addEventListener('pointermove', (event) => {
        if (event instanceof PointerEvent && event.isTrusted && event.isPrimary) {
          const previous = Number(element.getAttribute('data-e2e-primary-moves') ?? 0)
          element.setAttribute('data-e2e-primary-moves', String(previous + 1))
        }
      })
    })
    const before = { owner: ownerFrames(), teammate: teammateFrames() }
    try {
      await canvas.hover({ position: { x: 420, y: 145 } })
      await expect(page.locator('[data-canvas-peer]').getByText('Design Teammate', { exact: true })).toBeVisible()
    } catch (error) {
      const presenceCounts = {
        before,
        after: { owner: ownerFrames(), teammate: teammateFrames() },
        trustedPrimaryMoves: Number(await canvas.getAttribute('data-e2e-primary-moves', { timeout: 500 }).catch(() => null)) || 0,
        ownerMarkers: await peerMarkerCount(page),
        teammateMarkers: await peerMarkerCount(second),
      }
      console.error('Design presence diagnostics:', JSON.stringify(presenceCounts))
      await test.info().attach('design-presence-diagnostics.json', { body: JSON.stringify(presenceCounts), contentType: 'application/json' })
      throw error
    }
    const tokens = [unique('First layer'), unique('Second layer')]
    await Promise.all([addLayer(page, tokens[0], 0.25), addLayer(second, tokens[1], 0.6)])
    for (const browserPage of [page, second]) {
      for (const token of tokens) await expect(layers(browserPage, token)).toBeVisible({ timeout: 60_000 })
    }
    await expect.poll(async () => {
      const archive = await archiveDocument(page, id)
      return tokens.every((token) => archive.includes(token))
    }, { timeout: 75_000 }).toBe(true)

    await Promise.all([open(page, id), open(second, id)])
    for (const browserPage of [page, second]) {
      for (const token of tokens) await expect(layers(browserPage, token)).toBeVisible({ timeout: 60_000 })
    }
    const revoked = await page.request.delete(`/shares/${share.id}`, { headers: await headers(page) })
    expect(revoked.status()).toBe(204)
    await expect(second.getByText(/Disconnected/)).toBeVisible({ timeout: 30_000 })
    expect((await second.request.get(`/files/${id}/edit/design`)).status()).toBe(404)
  } finally {
    await context.close()
  }
})
