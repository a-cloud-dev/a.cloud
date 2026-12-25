import type { SearchKind } from '@/types/api'
import { withQuery } from '@/http/url'

const KINDS: readonly SearchKind[] = ['file', 'person', 'plugin']
const DAY_SECONDS = 86_400

export const DATE_DAYS: Record<string, number> = { day: 1, week: 7, month: 30, year: 365 }

export type Narrowing = { kinds?: readonly SearchKind[]; cursor?: string | null; from?: number | null; longer?: boolean }

export function kindsOf(url: string): SearchKind[] {
  const raw = new URL(url, 'http://local').searchParams.get('kinds') ?? ''
  return KINDS.filter((kind) => raw.split(',').includes(kind))
}

export function cursorOf(url: string): string | null {
  return new URL(url, 'http://local').searchParams.get('cursor')
}

export function fromOf(url: string): number | null {
  const raw = Number(new URL(url, 'http://local').searchParams.get('from'))
  return Number.isFinite(raw) && raw > 0 ? raw : null
}

export function isLonger(url: string): boolean {
  return new URL(url, 'http://local').searchParams.get('longer') === 'true'
}

export function resultsHref(query: string, narrowing: Narrowing = {}): string {
  return withQuery('/search/results', { q: query, kinds: (narrowing.kinds ?? []).join(','), cursor: narrowing.cursor, from: narrowing.from, longer: narrowing.longer === true ? true : undefined })
}

export function appSearchHref(query: string, kind: SearchKind): string {
  return resultsHref(query.trim(), { kinds: [kind] })
}

export function wantsEverywhere(event: { key: string; shiftKey: boolean }): boolean {
  return event.key === 'Enter' && event.shiftKey
}

export function sinceSeconds(label: string, nowMs: number): number | null {
  const days = DATE_DAYS[label]
  return days === undefined ? null : Math.floor(nowMs / 1000) - days * DAY_SECONDS
}

export function personOperator(name: string): string {
  return `von:"${name.replaceAll('"', '')}"`
}

export function withPerson(query: string, name: string): string {
  const operator = personOperator(name)
  return query.includes(operator) ? query : `${query} ${operator}`.trim()
}

export function withoutPerson(query: string, name: string): string {
  return query.replace(personOperator(name), '').replace(/\s+/g, ' ').trim()
}

const OPERATOR = /\b(von|from|by|typ|type|in|vor|before|nach|after|am|on):("[^"]*"|\S+)/gi
const DATE_WORDS = /\b(heute|gestern|today|yesterday|(diese|letzte|diesen|letzten|this|last)\s+(woche|monat|week|month))\b/gi

export function withoutOperators(query: string): string {
  return query.replace(OPERATOR, ' ').replace(DATE_WORDS, ' ').replace(/\s+/g, ' ').trim()
}

export type Suggestion = { id: 'allTypes' | 'withoutOperators' | 'spelling' | 'fewer' | 'operators'; href: string | null }

export function suggestions(query: string, kinds: readonly SearchKind[], from: number | null): Suggestion[] {
  const plain = withoutOperators(query)
  const out: Suggestion[] = []
  if (kinds.length > 0) out.push({ id: 'allTypes', href: resultsHref(query, { from }) })
  if (plain !== query.trim() && plain !== '') out.push({ id: 'withoutOperators', href: resultsHref(plain, { kinds }) })
  out.push({ id: 'spelling', href: null }, { id: 'fewer', href: null }, { id: 'operators', href: null })
  return out
}
