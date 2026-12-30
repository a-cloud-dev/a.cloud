import { createServer, type IncomingMessage, type ServerResponse } from 'node:http'
import { existsSync, readFileSync, statSync } from 'node:fs'
import { extname, join, normalize } from 'node:path'
import { randomBytes } from 'node:crypto'
import { fileURLToPath } from 'node:url'
import { resolvePage, type PageResult, type Session } from './pages.ts'
import { PASSWORD, USERS } from './store.ts'
import { liveRoom, onTheLine, openWatch, resetRooms } from './rooms.ts'
import { deviceStores, resetDevice, signInHere, steerDevice } from './device.ts'
import { pluginAsset, pluginCall, pluginPage, pluginVisit, resetPlugins } from './plugins.ts'

const root = fileURLToPath(new URL('../../', import.meta.url))
const buildDir = join(root, 'public', 'build')
const port = Number(process.env.PORT ?? 4010)
const MIME: Record<string, string> = { '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.woff': 'font/woff', '.json': 'application/json', '.html': 'text/html' }

type Body = Record<string, unknown>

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

const tokens = new WeakMap<Session, string>()

function sessionFor(request: IncomingMessage, setCookies: string[]): { session: Session; xsrf: string } {
  const jar = cookies(request)
  let session = sessions.get(jar.session ?? '')
  if (!session) {
    session = { id: randomBytes(12).toString('hex'), userId: null, errors: {} }
    sessions.set(session.id, session)
    setCookies.push(`session=${session.id}; Path=/; HttpOnly; SameSite=Lax`)
  }
  const xsrf = tokens.get(session) ?? randomBytes(16).toString('hex')
  tokens.set(session, xsrf)
  const isReading = request.method === 'GET'
  if (isReading && jar['XSRF-TOKEN'] !== xsrf) setCookies.push(`XSRF-TOKEN=${xsrf}; Path=/; SameSite=Lax`)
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
  const isPublic = path === '/favicon.svg' || path.startsWith('/suite-plugins/')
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
        ...built.css.flatMap((file) => [`<link rel="preload" as="style" href="/build/${file}">`, `<link rel="stylesheet" media="not all" href="/build/${file}">`]),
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
const BEGINS = { apps: [], defaults: {} }
const ALWAYS = ['plugin', 'view', 'files', 'watching']
const ONE_PAGE = { pageName: 'page', previousPage: null, nextPage: null, currentPage: 1 }

function pageObject(result: Extract<PageResult, { component: string }>, session: Session, url: string, request: IncomingMessage) {
  const user = USERS.find(({ id }) => id === session.userId) ?? null
  const partial = request.headers['x-inertia-partial-component'] === result.component
  const only = String(request.headers['x-inertia-partial-data'] ?? '').split(',').filter(Boolean)
  const props = partial && only.length > 0 ? { ...picked(result.props, only), ...picked(result.props, ALWAYS) } : result.props
  const errors = session.errors
  session.errors = {}
  return {
    component: result.component,
    ...('entries' in props ? { scrollProps: { entries: ONE_PAGE } } : {}),
    props: { ...props, openers: user ? OPENERS : undefined, begins: user ? BEGINS : undefined, errors, product: 'a.cloud', passwordMinLength: 10, notifications: user ? { unread: 2, items: [{ id: 'account-1', source: 'account', app: 'account', kind: 'new_device', details: { userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 Version/17.0 Mobile Safari/604.1', address: '84.130.12.5' }, at: Math.floor(Date.now() / 1000) - 600, read: false }, { id: 'files-4', source: 'files', app: 'files', kind: 'shared', details: { by: 'Lea Hoffmann', name: 'Preisliste 2027.xlsx' }, at: Math.floor(Date.now() / 1000) - 7200, read: false }] } : null, me: user, pluginApps: user ? PLUGIN_APPS : [] },
    url,
    version: manifest()?.version ?? 'dev',
    flash: {},
  }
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
    resetPlugins()
    resetDevice()
    resetRooms()
    sessions.clear()
    response.writeHead(204).end()
    return
  }
  if (path === '/__mock/device') {
    response.writeHead(200, { 'Content-Type': 'application/json' }).end(JSON.stringify(steerDevice(url.searchParams, sessions)))
    return
  }
  if (path === '/up') {
    response.writeHead(204).end()
    return
  }
  if (serveStatic(request, response, path)) return
  const inertia = request.headers['x-inertia'] === 'true'
  if (method !== 'GET' && request.headers['x-xsrf-token'] !== xsrf) {
    response.writeHead(403, { 'X-CSRF-Error': 'token-mismatch' }).end('Token mismatch')
    return
  }
  const body: Body = method === 'GET' ? {} : await readJson(request)
  if (path === '/device-stores') {
    response.writeHead(200, { 'Content-Type': 'application/json' }).end(JSON.stringify(deviceStores(session, body)))
    return
  }
  if (method === 'POST') await onTheLine(path)
  const live = method === 'POST' ? liveRoom(path, body) : null
  if (live) {
    response.writeHead(live.status, { 'Content-Type': 'application/json' }).end(JSON.stringify(live.body))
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
    const user = path === '/login' && body.password === PASSWORD ? USERS.find(({ username }) => username === body.login) : undefined
    signInHere(session, user?.id ?? null)
    if (path === '/logout' && inertia) {
      response.writeHead(409, { 'X-Inertia-Location': '/login' }).end()
      return
    }
    response.writeHead(303, { Location: user ? '/files' : '/login' }).end()
    return
  }
  const result = pluginPage(session, url, String(request.headers['x-inertia-partial-data'] ?? '').split(',')) ?? resolvePage(session, path)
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
