import type { AuditEventView } from '@/types/api'
import type { Translator } from '@/i18n'
import type { Signal } from '@/ui/theme/signal'
import { AUDIT_APPS, PERIODS, isAuditAction } from './actions'

const VISITOR = 'a visitor'

export type Filters = { actor: string; action: string; q: string; outcome: string; period: string }

const OUTCOME_SIGNALS: Record<string, Signal> = { ok: 'green', fail: 'red', failed: 'red', denied: 'amber', limited: 'amber' }

export function signalOf(outcome: string): Signal {
  return OUTCOME_SIGNALS[outcome] ?? 'gray'
}

export function outcomeText(t: Translator, outcome: string): string {
  if (outcome === 'ok' || outcome === 'fail' || outcome === 'failed' || outcome === 'denied') return t(`audit.outcome.${outcome}`)
  return outcome
}

export function actorText(t: Translator, entry: AuditEventView): string {
  if (entry.actor === '') return t('audit.server')
  if (entry.actor === VISITOR) return t('audit.visitor')
  if (entry.actor !== 'unknown') return entry.actor
  const claimed = entry.details.claimedLogin
  return claimed ? t('audit.unknownClaimed', { login: claimed }) : t('audit.unknown')
}

export function actionText(t: Translator, action: string): string {
  return isAuditAction(action) ? t(`audit.action.${action}`) : action
}

export function sentenceOf(t: Translator, entry: AuditEventView): string {
  const actor = actorText(t, entry)
  const object = entry.objectLabel || entry.objectType
  if (isAuditAction(entry.action)) return t(`audit.sentence.${entry.action}`, { actor, object })
  return object ? t('audit.sentence.generic', { actor, action: entry.action, object }) : t('audit.sentence.plain', { actor, action: entry.action })
}

export function filtersOf(url: string): Filters {
  const params = new URL(url, 'http://local').searchParams
  const from = Number(params.get('from') ?? 0)
  const age = from > 0 ? Math.floor(Date.now() / 1000) - from : 0
  const period = PERIODS.filter((entry) => entry.seconds > 0 && age > 0 && age <= entry.seconds + 60).map((entry) => entry.id)[0] ?? 'any'
  return { actor: params.get('actor') ?? '', action: params.get('action') ?? '', q: params.get('q') ?? '', outcome: params.get('outcome') ?? '', period }
}

export function queryOf(filters: Filters, before?: number): Record<string, string | number> {
  const seconds = PERIODS.find((entry) => entry.id === filters.period)?.seconds ?? 0
  const query: Record<string, string | number> = {}
  if (filters.actor) query.actor = filters.actor
  if (filters.action) query.action = filters.action
  if (filters.q) query.q = filters.q
  if (filters.outcome) query.outcome = filters.outcome
  if (seconds > 0) query.from = Math.floor(Date.now() / 1000) - seconds
  if (before) query.before = before
  return query
}

export function exportHref(filters: Filters): string {
  const params = new URLSearchParams(Object.entries(queryOf(filters)).map(([key, value]) => [key, String(value)]))
  const text = params.toString()
  return text ? `/admin/audit/export?${text}` : '/admin/audit/export'
}

export function appOf(action: string): (typeof AUDIT_APPS)[number]['id'] | null {
  return AUDIT_APPS.find((app) => app.prefixes === action)?.id ?? null
}

export function periodText(t: Translator, id: string): string {
  if (id === 'day' || id === 'week' || id === 'month') return t(`audit.period.${id}`)
  return t('audit.period.any')
}
