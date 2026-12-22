import type { MessageKey, Translator } from '@/i18n'
import { ACTION_LABELS, APP_LABELS, groupName, parseKey, personName, resourceLabel, type Data, type Draft } from './model'
import { ACTION_SUMMARIES, actionSummary } from './catalogueText'

type Pieces = Pick<Draft, 'effect' | 'app' | 'actions' | 'who' | 'scope' | 'condition' | 'role'>

export function appLabel(t: Translator, app: string): string {
  const key: MessageKey | undefined = APP_LABELS[app]
  return key ? t(key) : app
}

export function actionLabel(t: Translator, id: string): string {
  const key: MessageKey | undefined = ACTION_LABELS[id]
  if (key) return t(key)
  const summary = ACTION_SUMMARIES[id]
  return summary ? t(summary) : id
}

export function whoText(t: Translator, data: Data, who: string): string {
  const key = parseKey(who)
  if (!key) return t('admin.permissions.everyone')
  return key.kind === 'group' ? t('admin.permissions.groupName', { name: groupName(data, key.id) }) : personName(data, key.id)
}

export function scopeText(t: Translator, data: Data, pieces: Pick<Pieces, 'app' | 'scope'>): string {
  const key = parseKey(pieces.scope)
  return key ? resourceLabel(data, key) : t('admin.permissions.everywhere', { app: appLabel(t, pieces.app) })
}

export function whenText(t: Translator, pieces: Pick<Pieces, 'effect' | 'condition' | 'role'>): string {
  return pieces.effect === 'deny' && pieces.condition === 'role_below' && pieces.role ? t('admin.permissions.whenBelow', { role: pieces.role }) : ''
}

export function actionsText(t: Translator, data: Data, actions: readonly string[]): string {
  const summaries = actions.map((id) => actionSummary(t, id, data.catalogue.actions.find((entry) => entry.id === id)?.summary ?? id))
  return summaries.length === 0 ? t('admin.permissions.sentence.nothing') : summaries.join('; ')
}

export function sentence(t: Translator, data: Data, pieces: Pieces): string {
  const when = whenText(t, pieces)
  return t(pieces.effect === 'allow' ? 'admin.permissions.sentence.allow' : 'admin.permissions.sentence.deny', {
    who: whoText(t, data, pieces.who),
    what: actionsText(t, data, pieces.actions),
    scope: scopeText(t, data, pieces),
    when: when ? t('admin.permissions.sentence.when', { condition: when }) : '',
  })
}
