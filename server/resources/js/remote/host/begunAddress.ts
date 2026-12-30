import type { BegunMessage } from '@a-cloud/ui/begin'

const TELLS = 4

const textsIn = (value: unknown): string[] => {
  if (typeof value === 'string') return value.length < TELLS ? [] : [value]
  return typeof value === 'object' && value !== null ? Object.values(value).flatMap(textsIn) : []
}

const decoded = (text: string): string => {
  try {
    return decodeURIComponent(text)
  } catch {
    return text
  }
}

export function withoutValues({ pathname, search, searchParams, hash }: URL, values: BegunMessage['values']): string {
  const written = [...[...searchParams].flat(), decoded(hash)]
  const tells = textsIn(values).some((text) => written.some((one) => one.includes(text)))
  return tells ? pathname : `${pathname}${search}${hash}`
}
