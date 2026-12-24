import type { SearchAnswer } from '../js/types/api.ts'
import { ancestors, folderView, personOf, roleOf, toEntry, visibleTo } from './entries.ts'
import { adminUser, me, publicFolder, suggest, userOf, type Session } from './pages.ts'
import { iamApi, iamVisit } from './iam.ts'
import { searchApi } from './search.ts'
import { addNode, now, PASSWORD_APPS, type Node, type Store, type User } from './store.ts'

export type Body = Record<string, unknown>
export type ActionResult =
  | { kind: 'redirect'; to: string }
  | { kind: 'errors'; errors: Record<string, string> }
  | { kind: 'json'; status: number; body: unknown }
  | { kind: 'none' }

const back = (to: string): ActionResult => ({ kind: 'redirect', to })
const fail = (field: string, message: string): ActionResult => ({ kind: 'errors', errors: { [field]: message } })
const json = (body: unknown, status = 200): ActionResult => ({ kind: 'json', status, body })
const text = (value: unknown): string => (typeof value === 'string' ? value : '')
const num = (value: unknown): number => (typeof value === 'number' ? value : Number(value))

function need(store: Store, user: User, id: number, edit: boolean): Node | null {
  const node = store.nodes.get(id)
  if (!node) return null
  const role = roleOf(store, user, node)
  if (role === null || (edit && role === 'viewer')) return null
  return node
}

function subtree(store: Store, root: Node): Node[] {
  const out: Node[] = [root]
  for (const node of store.nodes.values()) if (node.parentId === root.id) out.push(...subtree(store, node))
  return out
}

function uniqueName(store: Store, parentId: number, name: string): string {
  const taken = new Set([...store.nodes.values()].filter((node) => node.parentId === parentId && node.trashedAt === null).map((node) => node.name))
  if (!taken.has(name)) return name
  const dot = name.lastIndexOf('.')
  const [stem, ext] = dot > 0 ? [name.slice(0, dot), name.slice(dot)] : [name, '']
  for (let counter = 2; ; counter += 1) if (!taken.has(`${stem} (${counter})${ext}`)) return `${stem} (${counter})${ext}`
}

export function visit(store: Store, session: Session, method: string, path: string, body: Body, referer: string): ActionResult {
  const user = userOf(store, session)
  const params = (pattern: RegExp) => path.match(pattern)
  if (path === '/setup' && store.needsSetup) {
    const created: User = { id: store.users.length + 1, username: text(body.username), displayName: text(body.displayName), email: null, isAdmin: true, isDisabled: false, quota: null, password: text(body.password), createdAt: now() }
    store.users.push(created)
    store.needsSetup = false
    session.userId = created.id
    return back('/files')
  }
  if (path === '/login') {
    const match = store.users.find((candidate) => (candidate.username === text(body.login) || candidate.email === text(body.login)) && candidate.password === text(body.password))
    if (!match || match.isDisabled) return fail('login', 'These credentials do not match our records.')
    session.userId = match.id
    return back('/files')
  }
  if (path === '/logout') {
    session.userId = null
    return back('/login')
  }
  const unlock = params(/^\/s\/([^/]+)\/unlock$/)
  if (unlock) {
    const found = publicFolder(store, unlock[1] ?? '', null)
    if (!found || found.share.password !== text(body.password)) return fail('password', 'Wrong password.')
    session.unlocked.add(unlock[1] ?? '')
    return back(`/s/${unlock[1]}`)
  }
  if (!user) return { kind: 'redirect', to: '/login' }
  return userVisit(store, user, method, path, body, referer)
}

function userVisit(store: Store, user: User, method: string, path: string, body: Body, referer: string): ActionResult {
  const flow = path.match(/^\/login\/flow\/([^/]+)$/)
  if (flow) {
    store.flows.delete(flow[1] ?? '')
    return back('/files')
  }
  if (path === '/account/password') {
    if (user.password !== text(body.currentPassword)) return fail('currentPassword', 'The current password is not correct.')
    user.password = text(body.newPassword)
    return back(referer)
  }
  const token = path.match(/^\/account\/apps\/(\d+)$/)
  if (token) {
    store.tokens = store.tokens.filter((candidate) => candidate.id !== Number(token[1]))
    return back(referer)
  }
  if (path === '/files/folders') {
    const parent = need(store, user, num(body.parentId), true)
    if (!parent) return fail('name', 'You cannot add things here.')
    const name = text(body.name)
    if (!name) return fail('name', 'Enter a name.')
    if ([...store.nodes.values()].some((node) => node.parentId === parent.id && node.trashedAt === null && node.name === name)) return fail('name', 'A folder or file with this name already exists.')
    addNode(store, { name, parentId: parent.id, ownerId: user.id, isDir: true, mime: 'inode/directory' })
    return back(referer)
  }
  if (path === '/files/trash' && method === 'DELETE') {
    for (const node of [...store.nodes.values()]) if (node.ownerId === user.id && node.trashedAt !== null) for (const gone of subtree(store, node)) store.nodes.delete(gone.id)
    return back(referer)
  }
  const fileAction = path.match(/^\/files\/(\d+)(?:\/(relocate|copy|star|trash|restore))?$/)
  if (fileAction) return fileVisit(store, user, method, Number(fileAction[1]), fileAction[2] ?? '', body, referer)
  const version = path.match(/^\/versions\/(\d+)\/restore$/)
  if (version) return back(referer)
  return user.isAdmin ? adminVisit(store, method, path, body, referer) : { kind: 'none' }
}

function fileVisit(store: Store, user: User, method: string, id: number, action: string, body: Body, referer: string): ActionResult {
  const node = need(store, user, id, action !== 'star')
  if (!node) return fail('name', 'Not found.')
  switch (action) {
    case 'star':
      if (body.isStarred === true) node.starredBy.add(user.id)
      else node.starredBy.delete(user.id)
      return back(referer)
    case 'trash':
      node.trashedAt = now()
      return back(referer)
    case 'restore':
      node.trashedAt = null
      return back(referer)
    case 'relocate':
    case 'copy': {
      const parent = need(store, user, num(body.parentId), true)
      const name = text(body.name)
      if (!parent || !name) return fail('name', 'Enter a name.')
      if (ancestors(store, parent).some((candidate) => candidate.id === node.id)) return fail('name', 'You cannot move a folder into itself.')
      if ([...store.nodes.values()].some((other) => other.parentId === parent.id && other.id !== node.id && other.trashedAt === null && other.name === name)) {
        return fail('name', 'A folder or file with this name already exists.')
      }
      if (action === 'copy') addNode(store, { ...node, id: undefined, parentId: parent.id, name, ownerId: user.id, starredBy: new Set(), modifiedAt: now() })
      else Object.assign(node, { parentId: parent.id, name, modifiedAt: now() })
      return back(referer)
    }
    default:
      if (method === 'DELETE') for (const gone of subtree(store, node)) store.nodes.delete(gone.id)
      return back(referer)
  }
}

function adminVisit(store: Store, method: string, path: string, body: Body, referer: string): ActionResult {
  if (iamVisit(method, path)) return back(referer)
  if (path === '/admin/users' && method === 'POST') {
    if (store.users.some((candidate) => candidate.username === text(body.username))) return fail('username', 'This username is taken.')
    store.users.push({
      id: Math.max(...store.users.map((candidate) => candidate.id)) + 1,
      username: text(body.username),
      displayName: text(body.displayName),
      email: text(body.email) || null,
      isAdmin: body.isAdmin === true,
      isDisabled: false,
      quota: body.quotaBytes === null ? null : num(body.quotaBytes),
      password: text(body.password),
      createdAt: now(),
    })
    return back(referer)
  }
  const target = path.match(/^\/admin\/users\/(\d+)(\/password)?$/)
  if (target) {
    const found = store.users.find((candidate) => candidate.id === Number(target[1]))
    if (!found) return fail('displayName', 'Not found.')
    if (target[2]) found.password = text(body.password)
    else if (method === 'DELETE') store.users = store.users.filter((candidate) => candidate.id !== found.id)
    else Object.assign(found, { displayName: text(body.displayName), email: text(body.email) || null, isAdmin: body.isAdmin === true, isDisabled: body.isDisabled === true, quota: body.quotaBytes === null ? null : num(body.quotaBytes) })
    return back(referer)
  }
  if (path === '/admin/groups' && method === 'POST') {
    if (!text(body.name)) return fail('name', 'Enter a name.')
    store.groups.push({ id: Math.max(0, ...store.groups.map((group) => group.id)) + 1, name: text(body.name), members: new Set() })
    return back(referer)
  }
  const group = path.match(/^\/admin\/groups\/(\d+)(\/members)?$/)
  if (group) {
    const found = store.groups.find((candidate) => candidate.id === Number(group[1]))
    if (!found) return fail('name', 'Not found.')
    if (group[2] && Array.isArray(body.userIds)) found.members = new Set(body.userIds.map(num))
    else if (method === 'DELETE') store.groups = store.groups.filter((candidate) => candidate.id !== found.id)
    return back(referer)
  }
  return { kind: 'none' }
}

export function httpApi(store: Store, session: Session, method: string, path: string, query: URLSearchParams, body: Body): ActionResult | null {
  const user = userOf(store, session)
  if (!user) return null
  const iam = iamApi(store, method, path, body)
  if (iam) return json(iam.body, iam.status)
  const search = searchApi(method, path, body)
  if (search) return json(search.body, search.status)
  if (path === '/account/apps' && method === 'POST') {
    const created = { id: Math.max(0, ...store.tokens.map((token) => token.id)) + 1, userId: user.id, name: text(body.name), createdAt: now(), lastUsedAt: null, lastIp: null, app: PASSWORD_APPS.find((app) => app.id === text(body.app)) ?? null }
    store.tokens.push(created)
    return json({ token: created, secret: `acl-${Math.random().toString(36).slice(2, 8)}-${Math.random().toString(36).slice(2, 8)}-${Math.random().toString(36).slice(2, 8)}` })
  }
  if (path === '/search') {
    const q = (query.get('q') ?? '').toLowerCase()
    const files = visibleTo(store, user).filter((node) => node.name.toLowerCase().includes(q)).slice(0, 5).map((node) => toEntry(store, user, node))
    const answer: SearchAnswer = { files, people: [], late: [], groups: [], facets: { kinds: [], people: [], dates: [] }, parsed: [], semantic: false, reranked: false, tookMs: 0, nextCursor: null }
    return json(answer)
  }
  if (path === '/files/suggest') return json(suggest(store, user, query.get('q') ?? ''))
  if (path === '/share-targets') {
    const q = (query.get('q') ?? '').toLowerCase()
    const people = store.users.filter((candidate) => candidate.id !== user.id && !candidate.isDisabled && `${candidate.displayName} ${candidate.username}`.toLowerCase().includes(q)).map((candidate) => personOf(store, candidate.id))
    const groups = store.groups.filter((candidate) => candidate.name.toLowerCase().includes(q)).map((candidate) => ({ id: candidate.id, name: candidate.name, memberCount: candidate.members.size }))
    return json({ people, groups })
  }
  const children = path.match(/^\/files\/folders\/(\d+)\/children$/)
  if (children) {
    const node = need(store, user, Number(children[1]), false)
    return node ? json(folderView(store, user, node, null)) : json({ code: 'not_found', message: 'Not found', field: null }, 404)
  }
  const nodePath = path.match(/^\/files\/(\d+)(?:\/(versions|shares))?$/)
  if (nodePath) return nodeApi(store, user, method, Number(nodePath[1]), nodePath[2] ?? '', body)
  return shareApi(store, user, method, path, body)
}

function shareView(store: Store, share: Store['shares'][number]) {
  const person = share.kind === 'user' ? personOf(store, share.targetId ?? 0) : null
  const group = share.kind === 'group' ? store.groups.find((candidate) => candidate.id === share.targetId) : null
  const grantee = person ? { kind: 'user', person } : group ? { kind: 'group', id: group.id, name: group.name } : { kind: 'link', url: `/s/${share.token}`, hasPassword: share.password !== null }
  return { id: share.id, nodeId: share.nodeId, grantee, role: share.role, expiresAt: share.expiresAt }
}

function nodeApi(store: Store, user: User, method: string, id: number, sub: string, body: Body): ActionResult {
  const node = need(store, user, id, false)
  if (!node) return json({ code: 'not_found', message: 'Not found', field: null }, 404)
  if (sub === 'versions') return json([{ id: id * 10 + 1, size: 1200, modifiedAt: node.modifiedAt }, { id: id * 10 + 2, size: 1100, modifiedAt: node.modifiedAt - 86_400 * 2 }, { id: id * 10 + 3, size: 900, modifiedAt: node.modifiedAt - 86_400 * 9 }])
  if (sub === 'shares' && method === 'GET') return json(store.shares.filter((share) => share.nodeId === id).map((share) => shareView(store, share)))
  if (sub === 'shares') {
    const grantee: { kind?: string; id?: number } = typeof body.grantee === 'object' && body.grantee !== null ? body.grantee : {}
    const created = {
      id: Math.max(0, ...store.shares.map((share) => share.id)) + 1,
      nodeId: id,
      kind: grantee.kind === 'group' ? 'group' : grantee.kind === 'user' ? 'user' : 'link',
      targetId: grantee.id ?? null,
      role: body.role === 'editor' ? 'editor' : 'viewer',
      expiresAt: typeof body.expiresAt === 'number' ? body.expiresAt : null,
      password: text(body.password) || null,
      token: grantee.kind === 'link' ? Math.random().toString(36).slice(2, 12) : null,
    } satisfies Store['shares'][number]
    store.shares.push(created)
    return json(shareView(store, created), 201)
  }
  return json(toEntry(store, user, node))
}

function shareApi(store: Store, user: User, method: string, path: string, body: Body): ActionResult | null {
  const match = path.match(/^\/shares\/(\d+)$/)
  const share = match ? store.shares.find((candidate) => candidate.id === Number(match[1])) : undefined
  if (!match || !share || !need(store, user, share.nodeId, false)) return null
  if (method === 'DELETE') {
    store.shares = store.shares.filter((candidate) => candidate.id !== share.id)
    return { kind: 'json', status: 204, body: null }
  }
  share.role = body.role === 'editor' ? 'editor' : 'viewer'
  share.expiresAt = typeof body.expiresAt === 'number' ? body.expiresAt : null
  const password: { kind?: string; password?: string } = typeof body.password === 'object' && body.password !== null ? body.password : {}
  if (password.kind === 'set') share.password = password.password ?? null
  if (password.kind === 'clear') share.password = null
  return json(shareView(store, share))
}

export { adminUser, me, uniqueName }
