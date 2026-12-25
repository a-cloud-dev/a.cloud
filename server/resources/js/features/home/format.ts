import type { Locale } from '@/i18n'

const dateCache = new Map<string, Intl.DateTimeFormat>()

function cachedDate(locale: Locale, key: string, options: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  const id = `${locale}:${key}`
  const hit = dateCache.get(id)
  if (hit) return hit
  const created = new Intl.DateTimeFormat(locale, options)
  dateCache.set(id, created)
  return created
}

export function clockTime(ms: number, locale: Locale, zone?: string): string {
  const timeZone = zone || undefined
  return cachedDate(locale, `clock:${zone ?? ''}`, { timeStyle: 'short', timeZone }).format(ms)
}

export function longDate(ms: number, locale: Locale): string {
  return cachedDate(locale, 'long', { weekday: 'long', day: 'numeric', month: 'long' }).format(ms)
}

