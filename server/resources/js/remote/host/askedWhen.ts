import type { Locale } from '@/i18n'
import type { DialogAsked, FieldAsked } from '../surface/protocol.ts'
import { readField, type Draft } from './askedFields.ts'
import { tabsOf } from './askedTabs.ts'

type When = NonNullable<FieldAsked['when']>
type Value = string | number | boolean | null | undefined

function conditionsOf(asked: DialogAsked): Map<string, When[]> {
  const all = new Map<string, When[]>()
  for (const { fields } of tabsOf(asked))
    for (const [key, part] of Object.entries(fields)) {
      const own = part.when ? [part.when] : []
      if (part.kind !== 'section') all.set(key, own)
      else for (const [name, field] of Object.entries(part.fields)) all.set(name, field.when ? [...own, field.when] : own)
    }
  return all
}

export function valueOf(asked: DialogAsked, drafts: Record<string, Draft>, locale: Locale): (key: string) => Value {
  const fields = new Map(tabsOf(asked).flatMap(({ named }) => named))
  return (key) => {
    const field = fields.get(key)
    if (!field) return undefined
    const read = readField(field, drafts[key] ?? null, Object.hasOwn(drafts, key), locale)
    return 'value' in read ? read.value : undefined
  }
}

export function shownKeys(asked: DialogAsked, valueAt: (key: string) => Value): ReadonlySet<string> {
  const conditions = conditionsOf(asked)
  const isShown = (key: string): boolean =>
    (conditions.get(key) ?? []).every(({ field, is }) => {
      const value = valueAt(field)
      return isShown(field) && (Array.isArray(is) ? is.some((one) => one === value) : is === value)
    })
  return new Set([...conditions.keys()].filter(isShown))
}

export function fieldsAstray(asked: DialogAsked): string[] {
  const conditions = conditionsOf(asked)
  const isSettled = (key: string, above: readonly string[]): boolean =>
    !above.includes(key) && conditions.has(key) && (conditions.get(key) ?? []).every(({ field }) => isSettled(field, [...above, key]))
  return [...conditions.keys()].filter((key) => !isSettled(key, []))
}
