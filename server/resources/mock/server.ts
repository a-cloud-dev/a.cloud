import { createServer, type IncomingMessage, type ServerResponse } from 'node:http'
import { existsSync, readFileSync, statSync } from 'node:fs'
import { extname, join, normalize } from 'node:path'
import { randomBytes } from 'node:crypto'
import { fileURLToPath } from 'node:url'
import { httpApi, visit, me, type Body } from './actions.ts'
import { resolvePage, userOf, type PageResult, type Session } from './pages.ts'
import { streams } from './streams.ts'
import { createStore, type Store } from './store.ts'
import { liveRoom, onTheLine, openWatch, resetRooms } from './rooms.ts'
import { pluginAsset, pluginCall, pluginPage, pluginVisit, resetPlugins } from './plugins.ts'

const root = fileURLToPath(new URL('../../', import.meta.url))
const buildDir = join(root, 'public', 'build')
const galleryDir = join(root, 'gallery-dist')
const port = Number(process.env.PORT ?? 4010)
const MIME: Record<string, string> = { '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.woff': 'font/woff', '.json': 'application/json', '.html': 'text/html' }

let store: Store = createStore(false)
const PLUGIN_APPS = [
  { id: 'notes', name: 'Notes', icon: 'note', href: '/apps/notes' },
  { id: 'harbour', name: 'Harbour', icon: 'board', href: '/apps/harbour' },
]

const sessions = new Map<string, Session>()

type Manifest = Record<string, { file: string; css?: string[]; imports?: string[] }>

function cssOf(parsed: Manifest, key: string, seen = new Set<string>()): string[] {
  if (seen.has(key)) return []
  seen.add(key)
  const item = parsed[key]
  return item ? [...(item.css ?? []), ...(item.imports ?? []).flatMap((child) => cssOf(parsed, child, seen))] : []
}

function manifest(): { entry: string; css: string[]; page: Manifest; version: string } | null {
  const path = [join(buildDir, 'manifest.json'), join(buildDir, '.vite', 'manifest.json')].find(existsSync)
  if (!path) return null
  const parsed: Manifest = JSON.parse(readFileSync(path, 'utf8'))
  const entry = parsed['resources/js/app.tsx']
  if (!entry) return null
  return { entry: entry.file, css: cssOf(parsed, 'resources/js/app.tsx'), page: parsed, version: String(statSync(path).mtimeMs) }
}

function cookies(request: IncomingMessage): Record<string, string> {
  return Object.fromEntries((request.headers.cookie ?? '').split('; ').filter(Boolean).map((part) => {
    const index = part.indexOf('=')
    return [part.slice(0, index), decodeURIComponent(part.slice(index + 1))]
  }))
}

function sessionFor(request: IncomingMessage, setCookies: string[]): { session: Session; xsrf: string } {
  const jar = cookies(request)
  let session = sessions.get(jar.session ?? '')
  if (!session) {
    session = { id: randomBytes(12).toString('hex'), userId: null, unlocked: new Set(), errors: {}, flash: null }
    sessions.set(session.id, session)
    setCookies.push(`session=${session.id}; Path=/; HttpOnly; SameSite=Lax`)
  }
  let xsrf = jar['XSRF-TOKEN']
  if (!xsrf) {
    xsrf = randomBytes(16).toString('hex')
    setCookies.push(`XSRF-TOKEN=${xsrf}; Path=/; SameSite=Lax`)
  }
  return { session, xsrf }
}

async function readJson(request: IncomingMessage): Promise<Body> {
  const chunks: Buffer[] = []
  for await (const chunk of request) chunks.push(Buffer.from(chunk))
  const text = Buffer.concat(chunks).toString('utf8')
  if (!text) return {}
  try {
    return JSON.parse(text)
  } catch {
    return Object.fromEntries(new URLSearchParams(text))
  }
}

function serveStatic(request: IncomingMessage, response: ServerResponse, path: string): boolean {
  const isPublic = path === '/favicon.svg' || path === '/store-icon.svg' || path.startsWith('/suite-plugins/')
  const file = path.startsWith('/build/') ? join(buildDir, normalize(path.slice(7))) : isPublic ? join(root, 'public', normalize(path)) : null
  if (!file || !file.startsWith(root) || !existsSync(file) || !statSync(file).isFile()) return false
  const accepts = String(request.headers['accept-encoding'] ?? '')
  const variant = accepts.includes('br') && existsSync(`${file}.br`) ? 'br' : accepts.includes('gzip') && existsSync(`${file}.gz`) ? 'gzip' : null
  const headers: Record<string, string> = { 'Content-Type': MIME[extname(file)] ?? 'application/octet-stream', 'Cache-Control': 'public, max-age=31536000, immutable' }
  if (variant) headers['Content-Encoding'] = variant
  response.writeHead(200, headers)
  response.end(readFileSync(variant === 'br' ? `${file}.br` : variant === 'gzip' ? `${file}.gz` : file))
  return true
}

function renderHtml(page: object, component: string, nonce: string): string {
  const built = manifest()
  const json = JSON.stringify(page).replaceAll('<', '\\u003c')
  const pageEntry = built?.page[`resources/js/pages/${component}.tsx`]
  const tags = built
    ? [
        ...built.css.map((file) => `<link rel="stylesheet" href="/build/${file}">`),
        `<script type="module" src="/build/${built.entry}" nonce="${nonce}"></script>`,
        pageEntry ? `<link rel="modulepreload" href="/build/${pageEntry.file}">` : '',
      ].join('\n')
    : '<p>Run the build first.</p>'
  return `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"><meta name="color-scheme" content="light dark"><link rel="icon" type="image/svg+xml" href="/favicon.svg?v=3"><title>a.cloud</title>
<script nonce="${nonce}">${readFileSync(join(root, 'resources', 'views', 'app.html'), 'utf8').match(/<script nonce="\{\{ csp_nonce\(\) \}\}">([\s\S]*?)<\/script>/)?.[1] ?? ''}</script>
${tags}</head><body><script data-page="app" type="application/json">${json}</script><div id="app"></div></body></html>`
}

function picked(props: Record<string, unknown>, only: readonly string[]): Record<string, unknown> {
  return Object.fromEntries(
    Object.entries(props).flatMap(([key, value]) => {
      if (only.includes(key)) return [[key, value]]
      const nested = only.filter((name) => name.startsWith(`${key}.`)).map((name) => name.slice(key.length + 1))
      return nested.length > 0 && typeof value === 'object' && value !== null ? [[key, picked({ ...value }, nested)]] : []
    }),
  )
}

const CREATES = [['docx', 'Document'], ['xlsx', 'Spreadsheet'], ['pptx', 'Presentation']].map(([extension, en]) => ({ extension, names: { en }, icon: null }))
const OPENERS = { apps: [{ id: 'office', name: 'Office', logo: null, extensions: ['docx', 'xlsx', 'pptx'], types: [], creates: CREATES }], defaults: {} }
const ONE_PAGE = { pageName: 'page', previousPage: null, nextPage: null, currentPage: 1 }

function pageObject(result: Extract<PageResult, { component: string }>, session: Session, url: string, request: IncomingMessage) {
  const user = userOf(store, session)
  const partial = request.headers['x-inertia-partial-component'] === result.component
  const only = String(request.headers['x-inertia-partial-data'] ?? '').split(',').filter(Boolean)
  const props = partial && only.length > 0 ? picked(result.props, only) : result.props
  const errors = session.errors
  session.errors = {}
  return {
    component: result.component,
    ...('entries' in props ? { scrollProps: { entries: ONE_PAGE } } : {}),
    props: { ...props, openers: user ? OPENERS : undefined, errors, product: 'a.cloud', notifications: user ? { unread: 2, items: [{ id: 'account-1', source: 'account', app: 'account', kind: 'new_device', details: { userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 Version/17.0 Mobile Safari/604.1', address: '84.130.12.5' }, at: Math.floor(Date.now() / 1000) - 600, read: false }, { id: 'files-4', source: 'files', app: 'files', kind: 'shared', details: { by: 'Lea Hoffmann', name: 'Preisliste 2027.xlsx' }, at: Math.floor(Date.now() / 1000) - 7200, read: false }] } : null, me: user ? me(store, user) : null, pluginApps: user ? PLUGIN_APPS : [] },
    url,
    version: manifest()?.version ?? 'dev',
    flash: {},
  }
}

function serveComponents(response: ServerResponse, path: string, nonce: string): boolean {
  const file = path === '/components' ? 'components.html' : /^\/assets\/[\w.-]+$/.test(path) ? path.slice(1) : null
  if (!file || !existsSync(join(galleryDir, file))) return false
  const content = readFileSync(join(galleryDir, file))
  response.writeHead(200, { 'Content-Type': MIME[extname(file)] ?? 'application/octet-stream' })
  response.end(file.endsWith('.html') ? content.toString('utf8').replaceAll('<script ', `<script nonce="${nonce}" `) : content)
  return true
}

async function handle(request: IncomingMessage, response: ServerResponse): Promise<void> {
  const url = new URL(request.url ?? '/', 'http://local')
  const path = url.pathname
  const method = request.method ?? 'GET'
  const setCookies: string[] = []
  const { session, xsrf } = sessionFor(request, setCookies)
  const nonce = randomBytes(12).toString('base64')
  if (openWatch(request, response, path) || pluginAsset(request, response, path)) return
  const originalWriteHead = response.writeHead.bind(response)
  response.writeHead = (status: number, ...rest: never[]) => {
    if (setCookies.length > 0) response.setHeader('Set-Cookie', setCookies)
    response.setHeader('Content-Security-Policy', `default-src 'self'; script-src 'nonce-${nonce}' 'strict-dynamic'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; frame-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'self'`)
    return originalWriteHead(status, ...rest)
  }
  if (path === '/__mock/reset' && method === 'POST') {
    store = createStore(url.searchParams.get('fresh') === '1')
    resetPlugins()
    resetRooms()
    sessions.clear()
    response.writeHead(204).end()
    return
  }
  if (path === '/api/v1/setup') {
    response.writeHead(200, { 'Content-Type': 'application/json' }).end(JSON.stringify({ needsSetup: store.needsSetup, productName: 'a.cloud' }))
    return
  }
  if (serveStatic(request, response, path) || serveComponents(response, path, nonce)) return
  if (await streams(store, session, request, response, path, url.searchParams)) return
  const inertia = request.headers['x-inertia'] === 'true'
  if (method !== 'GET' && request.headers['x-xsrf-token'] !== xsrf) {
    response.writeHead(403, { 'X-CSRF-Error': 'token-mismatch' }).end('Token mismatch')
    return
  }
  const body: Body = method === 'GET' ? {} : await readJson(request)
  if (method === 'POST') await onTheLine(path)
  const live = method === 'POST' ? liveRoom(path, body) : null
  if (live) {
    response.writeHead(live.status, { 'Content-Type': 'application/json' }).end(JSON.stringify(live.body))
    return
  }
  const wantsJson = !inertia && request.headers.accept?.includes('application/json') === true
  const api = wantsJson ? httpApi(store, session, method, path, url.searchParams, body) : null
  if (api && api.kind === 'json') {
    response.writeHead(api.status, { 'Content-Type': 'application/json' }).end(api.status === 204 ? undefined : JSON.stringify(api.body))
    return
  }
  const called = request.headers['x-plugin-call'] === '1' ? pluginCall(path) : null
  if (called) {
    response.writeHead(200, { 'Content-Type': 'application/json' }).end(JSON.stringify(called))
    return
  }
  const own = method === 'GET' ? null : pluginVisit(session, path, body, String(request.headers['x-plugin-files'] ?? ''))
  if (own !== null) {
    response.writeHead(303, { Location: own }).end()
    return
  }
  if (method !== 'GET') {
    const result = visit(store, session, method, path, body, url.searchParams.get('back') ?? new URL(request.headers.referer ?? 'http://local/files').pathname + new URL(request.headers.referer ?? 'http://local/files').search)
    if (result.kind === 'errors') {
      session.errors = result.errors
      const referer = new URL(request.headers.referer ?? 'http://local/files')
      response.writeHead(303, { Location: `${referer.pathname}${referer.search}`, 'X-Inertia': 'true' }).end()
      return
    }
    response.writeHead(303, { Location: result.kind === 'redirect' ? result.to : '/files' }).end()
    return
  }
  const result = pluginPage(session, url, String(request.headers['x-inertia-partial-data'] ?? '').split(',')) ?? resolvePage(store, session, path, url.searchParams)
  if ('redirect' in result) {
    response.writeHead(inertia ? 303 : 302, { Location: result.redirect }).end()
    return
  }
  if (inertia && request.headers['x-inertia-version'] !== (manifest()?.version ?? 'dev') && manifest()) {
    response.writeHead(409, { 'X-Inertia-Location': request.url ?? '/' }).end()
    return
  }
  const page = 'component' in result
    ? pageObject(result, session, `${path}${url.search}`, request)
    : pageObject({ component: 'Error', props: { error: { status: result.status, message: result.message } } }, session, path, request)
  if (inertia) {
    response.writeHead('component' in result ? 200 : result.status, { 'Content-Type': 'application/json', 'X-Inertia': 'true', Vary: 'X-Inertia' }).end(JSON.stringify(page))
    return
  }
  response.writeHead('component' in result ? 200 : result.status, { 'Content-Type': 'text/html; charset=utf-8', Vary: 'X-Inertia' }).end(renderHtml(page, page.component, nonce))
}

createServer((request, response) => {
  handle(request, response).catch((failure: unknown) => {
    console.error(failure)
    if (!response.headersSent) response.writeHead(500)
    response.end('Mock server error')
  })
}).listen(port, '127.0.0.1', () => console.log(`mock listening on ${port}`))
