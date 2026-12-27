import type { DialogAsked, FactAsked, FieldAsked, FieldsAsked } from '../surface/protocol.ts'

type Part = FieldAsked | FactAsked

const partsOf = (fields: FieldsAsked): [string, Part][] => Object.entries(fields).flatMap(([key, part]): [string, Part][] => (part.kind === 'section' ? Object.entries(part.fields) : [[key, part]]))

const namedOf = (fields: FieldsAsked): [string, FieldAsked][] => partsOf(fields).flatMap(([key, part]): [string, FieldAsked][] => (part.kind === 'fact' ? [] : [[key, part]]))

export const tabsOf = ({ tabs, fields }: DialogAsked) => (tabs ?? [{ title: '', fields: fields ?? {} }]).map((tab) => ({ ...tab, named: namedOf(tab.fields) }))

const keysOf = (asked: DialogAsked): string[] => tabsOf(asked).flatMap(({ named }) => named.map(([key]) => key))

export const tabWith = (asked: DialogAsked, key: string | undefined): number => Math.max(0, tabsOf(asked).findIndex(({ named }) => named.some(([name]) => name === key)))

export function firstKeyOf(asked: DialogAsked, shown: ReadonlySet<string>): string | undefined {
  const keys = keysOf(asked).filter((key) => shown.has(key))
  return keys.find((key) => Object.hasOwn(asked.errors ?? {}, key)) ?? keys[0]
}

export function fieldsTwice(asked: DialogAsked): string[] {
  const keys = tabsOf(asked).flatMap(({ fields }) => partsOf(fields).map(([key]) => key))
  return [...new Set(keys.filter((key, at) => keys.indexOf(key) !== at))]
}
