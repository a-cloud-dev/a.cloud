import { appStore } from './appStore.ts'
import { iamProps } from './iam.ts'
import { searchProps } from './search.ts'
import { folderView, rootOf, roleOf, toEntry, ancestors, visibleTo } from './entries.ts'
import { calendarPage } from './calendar.ts'
import { homeOf as suiteHome } from './home.ts'
import { createStore, nodeSize, type Node, type Store, type User } from './store.ts'

export type Session = { id: string; userId: number | null; unlocked: Set<string>; errors: Record<string, string>; flash: string | null }
export type PageResult = { component: string; props: Record<string, unknown> } | { redirect: string } | { status: number; message: string }

const PAGE_SIZE = 100

const MAIL_DOMAINS = [
  { id: 1, name: 'example.org', isEnabled: true, dkimSelector: 'acloud', createdAt: 1_700_000_000 },
  { id: 2, name: 'example.net', isEnabled: false, dkimSelector: null, createdAt: 1_700_100_000 },
]

function folderPage(store: Store, user: User, node: Node): PageResult {
  const { folder, crumbs, entries } = folderView(store, user, node, null)
  return { component: 'files/Folder', props: { folder, crumbs, entries: { data: entries } } }
}

export function userOf(store: Store, session: Session): User | null {
  return store.users.find((candidate) => candidate.id === session.userId && !candidate.isDisabled) ?? null
}

export function adminUser(store: Store, user: User) {
  const used = [...store.nodes.values()].filter((node) => node.ownerId === user.id && !node.isDir).reduce((total, node) => total + nodeSize(node), 0)
  return {
    id: user.id,
    username: user.username,
    displayName: user.displayName,
    email: user.email,
    isAdmin: user.isAdmin,
    isDisabled: user.isDisabled,
    usage: { used, trashed: 0, quota: user.quota },
    createdAt: user.createdAt,
  }
}

export function me(store: Store, user: User) {
  const { id, username, displayName, email, isAdmin, usage } = adminUser(store, user)
  const trashed = [...store.nodes.values()].filter((node) => node.ownerId === user.id && node.trashedAt !== null && !node.isDir).reduce((total, node) => total + nodeSize(node), 0)
  return { id, username, displayName, email, isAdmin, usage: { ...usage, trashed } }
}

function collection(store: Store, user: User, kind: string, q: string): Node[] {
  const visible = visibleTo(store, user)
  switch (kind) {
    case 'recent':
      return visible.filter((node) => !node.isDir).sort((a, b) => b.modifiedAt - a.modifiedAt).slice(0, 60)
    case 'starred':
      return visible.filter((node) => node.starredBy.has(user.id))
    case 'shared':
      return visible.filter((node) => node.ownerId !== user.id && roleOf(store, user, node) !== null && !(ancestors(store, node).slice(0, -1).some((parent) => roleOf(store, user, parent) !== null && parent.ownerId !== user.id)))
    case 'trash':
      return [...store.nodes.values()].filter((node) => node.ownerId === user.id && node.trashedAt !== null)
    default:
      return visible.filter((node) => node.name.toLowerCase().includes(q.toLowerCase())).slice(0, 200)
  }
}

const GERMAN: Record<string, string> = { Documents: 'Dokumente', Photos: 'Fotos', Projects: 'Projekte', Music: 'Musik', Contracts: 'Verträge', Invoices: 'Rechnungen', 'Holiday 2026': 'Urlaub 2026', 'Q3 report.pdf': 'Quartalsbericht Q3.pdf', 'Budget 2027.csv': 'Budget 2027.xlsx', 'Meeting notes.txt': 'Besprechungsnotizen.docx', 'Roadmap.pptx': 'Roadmap Kundentag.pptx', 'Cover.svg': 'Titelbild Sommerfest.jpg', 'Forecast.xlsx': 'Prognose 2027.xlsx', 'Handbook.md': 'Mitarbeiterhandbuch.pdf', 'NDA Acme.pdf': 'Vertraulichkeitsvereinbarung.pdf' }

function homeOf(store: Store, user: User) {
  const visible = visibleTo(store, user)
  const folders = visible.filter((node) => node.isDir && node.parentId !== null).sort((a, b) => b.modifiedAt - a.modifiedAt)  .slice(0, 8).map((node) => ({ ...toEntry(store, user, node), name: GERMAN[node.name] ?? node.name }))
  const files = visible
    .filter((node) => !node.isDir && GERMAN[node.name] !== undefined)
    .sort((a, b) => b.modifiedAt - a.modifiedAt)
    .slice(0, 12)
    .map((node) => {
      const entry = { ...toEntry(store, user, node), name: GERMAN[node.name] ?? node.name }
      const own = node.ownerId === user.id
      return { entry, reason: own ? 'modified_by_me' : 'shared_with_me', at: node.modifiedAt, by: own ? null : entry.owner }
    })
  return { folders, files }
}

export function suggest(store: Store, user: User, q: string) {
  return { entries: collection(store, user, 'search', q).slice(0, 8).map((node) => toEntry(store, user, node)) }
}

export function publicFolder(store: Store, token: string, folderId: number | null) {
  const share = store.shares.find((candidate) => candidate.token === token)
  const root = share ? store.nodes.get(share.nodeId) : undefined
  if (!share || !root) return null
  const target = folderId === null ? root : store.nodes.get(folderId)
  if (!target || !ancestors(store, target).some((node) => node.id === root.id)) return null
  return { share, root, view: folderView(store, null, target, root.id) }
}

export function resolvePage(store: Store, session: Session, path: string, query: URLSearchParams): PageResult {
  const user = userOf(store, session)
  const guest = ['/setup', '/login']
  if (guest.includes(path)) {
    if (store.needsSetup && path === '/login') return { redirect: '/setup' }
    if (!store.needsSetup && path === '/setup') return { redirect: '/login' }
    return user ? { redirect: '/files' } : { component: path === '/setup' ? 'auth/Setup' : 'auth/Login', props: path === '/setup' ? {} : { login: { sso: [], ssoOnly: false, error: null } } }
  }
  const publicMatch = path.match(/^\/s\/([^/]+)(?:\/folders\/(\d+))?$/)
  if (publicMatch) {
    const found = publicFolder(store, publicMatch[1] ?? '', publicMatch[2] ? Number(publicMatch[2]) : null)
    if (!found) return { status: 404, message: 'Not found' }
    const locked = found.share.password !== null && !session.unlocked.has(found.share.token ?? '')
    const entry = toEntry(store, null, found.root)
    return {
      component: 'public/Share',
      props: { share: { needsPassword: locked, entry: locked ? null : entry }, view: locked || !found.root.isDir ? null : found.view },
    }
  }
  if (!user) return { redirect: store.needsSetup ? '/setup' : '/login' }
  if (path === '/') return { redirect: '/files' }
  if ((path === '/app-store' || path.startsWith('/admin')) && !user.isAdmin) return { status: 403, message: 'Forbidden' }
  const flow = path.match(/^\/login\/flow\/([^/]+)$/)
  if (flow) {
    const client = store.flows.get(flow[1] ?? '')
    return client ? { component: 'auth/ConnectClient', props: { flow: { clientName: client } } } : { status: 404, message: 'Not found' }
  }
  if (path === '/files') return folderPage(store, user, rootOf(store, user))
  const folder = path.match(/^\/files\/folders\/(\d+)$/)
  if (folder) {
    const node = store.nodes.get(Number(folder[1]))
    if (!node || !node.isDir || roleOf(store, user, node) === null) return { status: 404, message: 'Not found' }
    return folderPage(store, user, node)
  }
  if (path === '/calendar') return calendarPage()
  if (path === '/home') return { component: 'home/Home', props: { home: suiteHome(store, user, query.get('state') ?? 'day', Date.now()) } }
  if (path === '/meet') return { component: 'meet/Landing', props: { meet: { rooms: [{ code: 'abc-defg-hij', title: 'Sprint planning', lobby: true, chat: true, host: true, eventUid: null, link: '/meet/abc-defg-hij', createdAt: Math.floor(Date.now() / 1000) - 3600 }, { code: 'klm-nopq-rst', title: '', lobby: true, chat: true, host: true, eventUid: null, link: '/meet/klm-nopq-rst', createdAt: Math.floor(Date.now() / 1000) - 86400 }] } } }
  if (path === '/files/home') return { component: 'files/Home', props: { home: homeOf(store, user) } }
  const kind = path.match(/^\/files\/(recent|starred|shared|trash|search)$/)
  if (kind) {
    const name = kind[1] ?? 'recent'
    const q = query.get('q') ?? ''
    return {
      component: 'files/Collection',
      props: { collection: name, entries: collection(store, user, name, q).map((node) => toEntry(store, user, node)), ...(name === 'search' ? { query: q } : {}) },
    }
  }
  return resolveAccountAdmin(store, user, path, query)
}

function resolveAccountAdmin(store: Store, user: User, path: string, query: URLSearchParams): PageResult {
  switch (path) {
    case '/account':
      return { component: 'account/Profile', props: {} }
    case '/account/security':
      return { component: 'account/Security', props: { security: { hasPassword: true, twoFactorPolicy: 'optional', mustEnroll: false, totpEnabled: true, recoveryRemaining: 8, passkeys: [{ id: 1, name: 'Laptop', createdAt: 1_760_000_000, lastUsedAt: 1_765_000_000 }], notices: [], identities: [], linkable: [] } } }
    case '/account/sessions':
      return { component: 'account/Sessions', props: { sessions: [{ id: 1, device: 'Chrome on Linux', ip: '10.0.0.4', method: 'password', createdAt: 1_765_000_000, lastSeenAt: 1_765_100_000, isCurrent: true }, { id: 2, device: 'Firefox on macOS', ip: '10.0.0.9', method: 'passkey', createdAt: 1_764_000_000, lastSeenAt: 1_764_500_000, isCurrent: false }], apps: [{ id: 1, name: 'Phone sync', createdAt: 1_763_000_000, lastUsedAt: 1_765_000_000, lastIp: '10.0.0.7' }] } }
    case '/account/apps':
      return { component: 'account/Apps', props: { tokens: store.tokens.filter((token) => token.userId === user.id) } }
    case '/app-store':
      return { component: 'plugins/Store', props: { store: appStore } }
    case '/admin/store':
      return { redirect: '/app-store' }
    case '/admin': {
      const stored = [...store.nodes.values()].reduce((total, node) => total + nodeSize(node), 0)
      return { component: 'admin/Home', props: { stats: { users: store.users.length, files: store.nodes.size, storedBytes: stored, admins: store.users.filter((candidate) => candidate.isAdmin).length, groups: store.groups.length, teamFolders: 0, sessions: 1, mailDomains: 2, providers: 0, eventsToday: 12, failuresToday: 1, version: '0.1.0' } } }
    }
    case '/admin/permissions':
      return { component: 'admin/Permissions', props: iamProps(store) }
    case '/admin/search':
      return { component: 'admin/Search', props: searchProps() }
    case '/admin/mail':
      return { component: 'admin/Mail', props: { domains: MAIL_DOMAINS } }
    case '/admin/team-folders':
      return { component: 'admin/TeamFolders', props: { folders: [], groups: [], summary: { used: 0, trashed: 0, diskFree: 80_000_000_000, diskTotal: 100_000_000_000, top: [], nearQuota: [] } } }
    case '/admin/sso':
      return { component: 'admin/Sso', props: { providers: [], settings: { ssoOnly: false, twoFactorPolicy: 'optional', allowPrivateNetworks: false }, enrolled: [], security: { passwordMinLength: 10, totalSessions: 1, sessionUsers: [], tokenUsers: [] } } }
    case '/admin/health':
      return { component: 'admin/Health', props: { checks: [{ id: 'database', status: 'ok', facts: [{ key: 'latencyMs', value: '2' }, { key: 'migrationsApplied', value: '60' }, { key: 'migrationsExpected', value: '60' }] }, { id: 'version', status: 'ok', facts: [{ key: 'version', value: '0.1.0' }, { key: 'uptimeSeconds', value: '3600' }] }] } }
    case '/admin/audit':
      return { component: 'admin/Audit', props: { page: { events: [], hasMore: false }, settings: { retentionDays: 365 } } }
    case '/admin/users': {
      const q = query.get('q') ?? ''
      const offset = Number(query.get('offset') ?? 0)
      const matches = store.users.filter((candidate) => `${candidate.displayName} ${candidate.username} ${candidate.email ?? ''}`.toLowerCase().includes(q.toLowerCase()))
      return { component: 'admin/Users', props: { users: matches.slice(offset, offset + PAGE_SIZE).map((candidate) => adminUser(store, candidate)), query: q, offset, hasMore: matches.length > offset + PAGE_SIZE } }
    }
    case '/admin/groups':
      return { component: 'admin/Groups', props: { groups: store.groups.map((group) => ({ id: group.id, name: group.name, memberCount: group.members.size })) } }
    default: {
      const group = path.match(/^\/admin\/groups\/(\d+)$/)
      const found = group ? store.groups.find((candidate) => candidate.id === Number(group[1])) : undefined
      if (!found) return { status: 404, message: 'Not found' }
      const members = [...found.members].flatMap((id) => store.users.filter((candidate) => candidate.id === id)).map(({ id, username, displayName }) => ({ id, username, displayName }))
      return { component: 'admin/Group', props: { group: { id: found.id, name: found.name, memberCount: found.members.size }, members } }
    }
  }
}

export { createStore }
