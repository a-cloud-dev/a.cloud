import { createHash } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import type { IncomingMessage, ServerResponse } from 'node:http'
import { fileURLToPath } from 'node:url'
import * as v from 'valibot'
import { pageManifest, type PageManifest } from '@a-cloud/ui/manifest'
import { realmDocument } from '../js/remote/realm/document.ts'
import type { PageResult, Session } from './pages.ts'
import { closeRooms, loadAgain, loseStreams } from './rooms.ts'
import { pluginSurface, SURFACE_ASSETS } from './surfaces.ts'
import { createPluginData, pluginAction, pluginData, pluginTotal } from './pluginData.ts'

const fixtures = fileURLToPath(new URL('../../public/build/plugin-fixtures/', import.meta.url))
const manifests = fileURLToPath(new URL('../e2e-plugins/manifests/', import.meta.url))
const BUNDLES: Record<string, string> = { notes: 'notes', harbour: 'harbour', showcase: 'showcase', loop: 'trouble', memory: 'trouble', visits: 'trouble', escape: 'trouble', unknown: 'trouble', tampered: 'notes', flood: 'flood', easel: 'easel', cabinet: 'easel', trap: 'trouble', noise: 'trouble' }

const VAULTS = ['Easel', 'Cabinet'].map((name) => ({ id: name.toLowerCase(), name, logo: null, apps: [] }))

const LOGOS: Record<string, string> = { harbour: fileURLToPath(new URL('../js/apps/marks/store.svg', import.meta.url)) }

let data = createPluginData()
let log: string[] = []
let next: string | null = null
let edition = 0
let isDeveloped = false

const WATCHED: Readonly<Record<string, { url: string; key: string; watches: boolean }>> = { Draft: { url: '/watch/mock', key: 'draft', watches: false }, Year: { url: '/watch/mock', key: 'year', watches: true }, Sheet: { url: '/watch/mock', key: 'sheet', watches: true } }
let uploads: readonly { name: string; bytes: Buffer }[] = []

const ASKED = '/open/7'
let isOpened = false

export function resetPlugins(): void {
  isOpened = false
  data = createPluginData()
  log = []
  next = null
  edition = 0
  isDeveloped = false
  uploads = []
}

const read = (name: string): Buffer | null => (existsSync(`${fixtures}${name}.js`) ? Buffer.concat([readFileSync(`${fixtures}${name}.js`), Buffer.from('\n'.repeat(edition))]) : null)

const manifestOf = (bundle: string): PageManifest => v.parse(pageManifest, JSON.parse(readFileSync(`${manifests}${bundle}.json`, 'utf8')))

const digestOf = (name: string): string => createHash('sha256').update(read(name) ?? '').digest('hex')

function logoOf(id: string): string | null {
  const file = LOGOS[id]
  if (!file) return null
  return `/apps/${id}/logo/${createHash('sha256').update(readFileSync(file)).digest('hex')}`
}

function serveLogo(response: ServerResponse, path: string): boolean {
  const id = /^\/apps\/([a-z]+)\/logo\/[0-9a-f]{64}$/.exec(path)?.[1] ?? ''
  const file = LOGOS[id]
  if (!file) return false
  if (path !== logoOf(id)) response.writeHead(404).end()
  else response.writeHead(200, { 'content-type': 'image/svg+xml', 'x-content-type-options': 'nosniff', 'content-security-policy': "default-src 'none'; style-src 'unsafe-inline'; sandbox" }).end(readFileSync(file))
  return true
}

const uploaded = (id: string) => uploads[Number(id.slice(1)) - 1]

const named = (id: string): string => uploaded(id)?.name ?? id

function serveFiles(request: IncomingMessage, response: ServerResponse, path: string): boolean {
  if (/^\/apps\/[a-z]+\/uploads$/.test(path) && request.method === 'POST') {
    const name = new URL(request.url ?? '/', 'http://local').searchParams.get('name') ?? 'file'
    const chunks: Buffer[] = []
    request.on('data', (chunk: Buffer) => chunks.push(chunk))
    request.on('end', () => {
      uploads = [...uploads, { name, bytes: Buffer.concat(chunks) }]
      response.writeHead(201, { 'content-type': 'application/json' }).end(JSON.stringify({ id: `u${uploads.length}` }))
    })
    return true
  }
  const file = /^\/apps\/[a-z]+\/files\/(u\d+)$/.exec(path)
  if (!file) return false
  const found = uploaded(file[1] ?? '')
  if (!found) response.writeHead(404).end()
  else response.writeHead(200, { 'content-type': 'image/png', 'x-content-type-options': 'nosniff', 'content-security-policy': "default-src 'none'; sandbox" }).end(found.bytes)
  return true
}

export function pluginCall(path: string): object | null {
  return path === '/apps/showcase/parts/total' ? { data: pluginTotal(data) } : null
}

export function pluginAsset(request: IncomingMessage, response: ServerResponse, path: string): boolean {
  if (path === '/__mock/plugins/log') {
    response.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify(log))
    return true
  }
  if (path === '/__mock/plugins/update') {
    edition += 1
    const asked = new URL(request.url ?? '/', 'http://local').searchParams
    isDeveloped = asked.has('development')
    if (asked.has('unheard')) loseStreams()
    closeRooms('updated')
    loadAgain()
    response.writeHead(204).end()
    return true
  }
  if (path === '/__mock/plugins/next') {
    next = new URL(request.url ?? '/', 'http://local').searchParams.get('to')
    response.writeHead(204).end()
    return true
  }
  log.push(`${request.method} ${request.url}`)
  if (serveLogo(response, path) || serveFiles(request, response, path) || pluginSurface(request, response, path)) return true
  if (path === '/plugin-realm') {
    const realm = realmDocument()
    response.writeHead(200, realm.headers).end(realm.body)
    return true
  }
  const bundle = /^\/apps\/([a-z]+)\/bundle\/[0-9a-f]+\.js$/.exec(path)
  if (!bundle) return false
  const id = bundle[1] ?? ''
  const bytes = read(BUNDLES[id] ?? '')
  if (!bytes) response.writeHead(404).end()
  else response.writeHead(200, { 'content-type': 'application/octet-stream', 'x-content-type-options': 'nosniff', 'cache-control': 'private, max-age=31536000, immutable' }).end(id === 'tampered' ? Buffer.concat([bytes, Buffer.from(' ')]) : bytes)
  return true
}

export function pluginPage(session: Session, url: URL, only: readonly string[] = []): PageResult | null {
  if (next !== null && url.pathname.startsWith('/account/')) {
    const to = next
    next = null
    return { redirect: to }
  }
  const match = /^\/apps\/([a-z]+)(\/.*)?$/.exec(url.pathname)
  const id = match?.[1] ?? ''
  const bundle = BUNDLES[id]
  if (!match || !bundle) return null
  if (session.userId === null) return { redirect: '/login' }
  if (id === 'easel' && match[2] === '/outdated') return { component: 'plugins/View', props: { outdated: id, installedApps: [{ id, name: manifestOf(bundle).name, logo: null, apps: [] }] } }
  const isAsked = id === 'easel' && match[2] === ASKED
  if (isAsked && !isOpened) return { component: 'plugins/View', props: { unopened: { app: id, file: 7, name: 'Quartalsbericht 2027.docx', address: `${ASKED}${url.search}` }, installedApps: [{ id, name: manifestOf(bundle).name, logo: null, apps: [] }] } }
  const page = pluginData(data, id, isAsked ? '/' : (match[2] ?? '/'), url.searchParams, only, named)
  if (!page) return { status: 404, message: 'Not found' }
  const digest = digestOf(bundle)
  const received = data.received.map((file) => [named(file), `/apps/${id}/files/${file}`])
  const files = Object.fromEntries(id === 'easel' ? [['sample', `/apps/${id}/files/sample`]] : received)
  const manifest = manifestOf(bundle)
  const logo = logoOf(id)
  const installedApps = id === 'cabinet' || match[2] === '/vault' ? VAULTS : logo || id === 'easel' ? [{ id, name: manifest.name, logo, apps: [] }] : []
  return { component: 'plugins/View', props: { plugin: { id, ...manifest, digest, development: isDeveloped ? `1.0.0-dev.${edition}` : null, bundle: `/apps/${id}/bundle/${digest}.js`, logo, assets: manifest.surfaces ? SURFACE_ASSETS : null }, watching: WATCHED[page.view] ?? (isDeveloped ? { url: '/watch/mock', key: 'development', watches: true } : null), installedApps, badges: url.searchParams.has('counted') ? { [id]: Number(url.searchParams.get('counted')) } : undefined, files, ...page } }
}

export function pluginVisit(session: Session, path: string, body: Record<string, unknown>, attached: string): string | null {
  if (path === '/files/7/open') {
    isOpened = true
    return `/apps/${String(body.app)}${String(body.address)}`
  }
  if (!path.startsWith('/apps/')) return null
  if (path === '/apps/showcase/parts/files') {
    data = { ...data, received: [...data.received, ...attached.split(',').filter((file) => uploaded(file))] }
    return '/apps/showcase/parts'
  }
  const outcome = pluginAction(data, path, body)
  data = outcome.data
  session.errors = outcome.errors
  return outcome.location
}
