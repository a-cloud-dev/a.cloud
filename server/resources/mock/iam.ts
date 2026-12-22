import type { Store } from './store.ts'

type Body = Record<string, unknown>
type Reply = { status: number; body: unknown }

const ACTIONS = [
  { id: 'files.share.link', app: 'site', area: 'Files', summary: 'Create links that anyone with the address can open', grantable: true },
  { id: 'iam.manage', app: 'site', area: 'Admin', summary: 'Edit rules and read the access explainer', grantable: false },
]

const role = (name: string, level: number, summary: string, actions: string[]) => ({ name, level, summary, actions })

const CATALOGUE = {
  actions: ACTIONS,
  apps: [
    { app: 'site', label: 'Site', resourceKinds: ['system'], roles: [role('user', 1, 'A normal account.', ['files.share.link']), role('admin', 2, 'Runs the cloud and edits these rules.', ['files.share.link', 'iam.manage'])] },
  ],
}

const RESOURCES = [
  { kind: 'system', id: 0, label: 'The whole cloud' },
]

type Rule = { id: number; name: string; description: string; effect: string; actions: string[]; principal: unknown; scope: unknown; condition: string; conditionRole: string | null; enabled: boolean; builtIn: boolean; builtinKey: string | null; createdAt: number; updatedAt: number }

const rules: Rule[] = [
  { id: 2, name: 'No public links for Ada', description: '', effect: 'deny', actions: ['files.share.link'], principal: { kind: 'user', id: 1 }, scope: null, condition: 'always', conditionRole: null, enabled: true, builtIn: false, builtinKey: null, createdAt: 1_700_000_000, updatedAt: 1_700_000_000 },
]

export function iamProps(store: Store) {
  return {
    catalogue: CATALOGUE,
    rules,
    resources: RESOURCES,
    people: store.users.map((user) => ({ id: user.id, username: user.username, displayName: user.displayName })),
    groups: store.groups.map((group) => ({ id: group.id, name: group.name, memberCount: group.members.size })),
  }
}

function fields(body: Body) {
  return { name: String(body.name ?? ''), description: String(body.description ?? ''), effect: String(body.effect ?? 'deny'), actions: Array.isArray(body.actions) ? body.actions.map(String) : [], principal: body.principal ?? null, scope: body.scope ?? null, condition: String(body.condition ?? 'always'), conditionRole: typeof body.conditionRole === 'string' ? body.conditionRole : null, enabled: body.enabled === true }
}

function decision(allowed: boolean, summary: string, role: string | null) {
  return { allowed, hidden: false, role, summary, steps: [{ source: 'role', verdict: allowed ? 'allow' : 'deny', detail: summary, ruleId: null }, ...(allowed ? [] : [{ source: 'rule', verdict: 'deny', detail: 'No public links for Ada denies this', ruleId: 2 }])] }
}

export function iamVisit(method: string, path: string): boolean {
  const match = path.match(/^\/admin\/iam\/rules\/(\d+)$/)
  if (!match || method !== 'DELETE') return false
  const index = rules.findIndex((rule) => rule.id === Number(match[1]) && !rule.builtIn)
  if (index >= 0) rules.splice(index, 1)
  return true
}

export function iamApi(store: Store, method: string, path: string, body: Body): Reply | null {
  if (path === '/admin/iam/rules' && method === 'POST') {
    const created = { ...fields(body), id: Math.max(0, ...rules.map((rule) => rule.id)) + 1, builtIn: false, builtinKey: null, createdAt: 1_700_000_000, updatedAt: 1_700_000_000 }
    rules.push(created)
    return { status: 200, body: created }
  }
  const match = path.match(/^\/admin\/iam\/rules\/(\d+)$/)
  const found = match ? rules.find((rule) => rule.id === Number(match[1])) : undefined
  if (found && method === 'PUT') {
    Object.assign(found, found.builtIn ? { enabled: body.enabled === true } : fields(body))
    return { status: 200, body: found }
  }
  if (path === '/admin/iam/check') {
    const user = store.users.find((candidate) => candidate.id === Number(body.userId)) ?? store.users[0]
    const target = typeof body.resource === 'object' && body.resource !== null ? body.resource : {}
    const kind = 'kind' in target ? target.kind : null
    const id = 'id' in target ? target.id : null
    const label = RESOURCES.find((entry) => entry.kind === kind && entry.id === id)?.label ?? ''
    const allowed = body.action !== 'files.share.link'
    return { status: 200, body: { user: { id: user?.id ?? 1, username: user?.username ?? 'admin', displayName: user?.displayName ?? 'Admin' }, resource: body.resource, resourceLabel: label, action: body.action, decision: decision(allowed, allowed ? 'The role admin includes this action' : 'The rule No public links for Ada denies this', allowed ? 'admin' : 'user') } }
  }
  if (path === '/admin/iam/who-can') {
    return { status: 200, body: store.users.map((user) => ({ user: { id: user.id, username: user.username, displayName: user.displayName }, decision: decision(true, 'The role admin includes this action', 'admin') })) }
  }
  const access = path.match(/^\/admin\/iam\/users\/(\d+)\/access$/)
  if (access) {
    const user = store.users.find((candidate) => candidate.id === Number(access[1])) ?? store.users[0]
    return { status: 200, body: { user: { id: user?.id ?? 1, username: user?.username ?? 'admin', displayName: user?.displayName ?? 'Admin' }, holdings: [{ resource: { kind: 'system', id: 0 }, label: 'The whole cloud', role: 'admin', allowed: ['iam.manage'], denied: ['files.share.link'] }] } }
  }
  return null
}
