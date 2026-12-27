import type { DialogAsked, FieldAsked, FieldsAsked } from '../surface/protocol.ts'

const namedOf = (fields: FieldsAsked): [string, FieldAsked][] => Object.entries(fields).flatMap(([key, part]): [string, FieldAsked][] => (part.kind === 'section' ? Object.entries(part.fields) : [[key, part]]))

export const tabsOf = ({ tabs, fields }: DialogAsked) => (tabs ?? [{ title: '', fields: fields ?? {} }]).map((tab) => ({ ...tab, named: namedOf(tab.fields) }))

export const tabWith = (asked: DialogAsked, key: string | undefined): number => Math.max(0, tabsOf(asked).findIndex(({ named }) => named.some(([name]) => name === key)))

export function firstKeyOf(asked: DialogAsked, shown: ReadonlySet<string>): string | undefined {
  const keys = tabsOf(asked).flatMap(({ named }) => named.map(([key]) => key)).filter((key) => shown.has(key))
  return keys.find((key) => Object.hasOwn(asked.errors ?? {}, key)) ?? keys[0]
}

export function fieldsTwice(asked: DialogAsked): string[] {
  const keys = tabsOf(asked).flatMap(({ named }) => named.map(([key]) => key))
  return [...new Set(keys.filter((key, at) => keys.indexOf(key) !== at))]
}
