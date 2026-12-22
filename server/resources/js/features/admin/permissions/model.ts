import type { MessageKey } from '@/i18n'
import type { GroupView, IamCatalogueView, IamResourceOption, IamRuleRequest, IamRuleView, Person } from '@/types/api'

export type Data = { catalogue: IamCatalogueView; rules: IamRuleView[]; resources: IamResourceOption[]; people: Person[]; groups: GroupView[] }

export type Draft = {
  name: string
  description: string
  effect: 'allow' | 'deny'
  app: string
  actions: string[]
  who: string
  scope: string
  condition: 'always' | 'role_below'
  role: string
  enabled: boolean
}

export const APP_LABELS: Record<string, MessageKey | undefined> = {
  site: 'admin.permissions.app.site',
  chat: 'admin.permissions.app.chat',
  mail: 'admin.permissions.app.mail',
  collections: 'admin.permissions.app.collections',
  files: 'admin.permissions.app.files',
}

export const ACTION_LABELS: Record<string, MessageKey | undefined> = {
  'files.share.link': 'admin.permissions.action.files.share.link',
  'iam.manage': 'admin.permissions.action.iam.manage',
}

export function appOfAction(catalogue: IamCatalogueView, action: string): string | null {
  return catalogue.actions.find((entry) => entry.id === action)?.app ?? null
}

export function rolesOf(catalogue: IamCatalogueView, app: string): string[] {
  return catalogue.apps.find((entry) => entry.app === app)?.roles.map((role) => role.name) ?? []
}

export function resourcesFor(data: Data, app: string): IamResourceOption[] {
  const kinds = data.catalogue.apps.find((entry) => entry.app === app)?.resourceKinds ?? []
  return data.resources.filter((resource) => kinds.includes(resource.kind))
}

export const keyOf = (item: { kind: string; id: number }): string => `${item.kind}:${item.id}`

export function parseKey(key: string): { kind: string; id: number } | null {
  const [kind, id] = key.split(':')
  return kind && id ? { kind, id: Number(id) } : null
}

export function newDraft(app: string): Draft {
  return { name: '', description: '', effect: 'deny', app, actions: [], who: 'everyone', scope: 'all', condition: 'always', role: '', enabled: true }
}

export function draftOf(rule: IamRuleView, data: Data): Draft {
  const first = rule.actions[0]
  return {
    name: rule.name,
    description: rule.description,
    effect: rule.effect === 'allow' ? 'allow' : 'deny',
    app: (first ? appOfAction(data.catalogue, first) : null) ?? 'site',
    actions: rule.actions,
    who: rule.principal ? keyOf(rule.principal) : 'everyone',
    scope: rule.scope ? keyOf(rule.scope) : 'all',
    condition: rule.condition === 'role_below' ? 'role_below' : 'always',
    role: rule.conditionRole ?? '',
    enabled: rule.enabled,
  }
}

export function requestOf(draft: Draft): IamRuleRequest {
  const deny = draft.effect === 'deny' && draft.condition === 'role_below'
  return {
    name: draft.name.trim(),
    description: draft.description.trim() || null,
    effect: draft.effect,
    actions: draft.actions,
    principal: draft.who === 'everyone' ? null : parseKey(draft.who),
    scope: draft.scope === 'all' ? null : parseKey(draft.scope),
    condition: deny ? 'role_below' : 'always',
    conditionRole: deny ? draft.role : null,
    enabled: draft.enabled,
  }
}

export function personName(data: Data, id: number): string {
  const person = data.people.find((candidate) => candidate.id === id)
  return person ? person.displayName : `#${id}`
}

export function groupName(data: Data, id: number): string {
  return data.groups.find((candidate) => candidate.id === id)?.name ?? `#${id}`
}

export function resourceLabel(data: Data, key: { kind: string; id: number }): string {
  return data.resources.find((candidate) => candidate.kind === key.kind && candidate.id === key.id)?.label ?? `${key.kind} #${key.id}`
}
