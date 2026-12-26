import type { Locale } from './detect'

const API_TIME_UNIT_MS = 1000
const BYTE_UNITS = ['byte', 'kilobyte', 'megabyte', 'gigabyte', 'terabyte', 'petabyte'] as const
const numberCache = new Map<string, Intl.NumberFormat>()
const dateCache = new Map<string, Intl.DateTimeFormat>()
const listCache = new Map<Locale, Intl.ListFormat>()
const formatterCache = new Map<Locale, Formatter>()

function cachedNumber(locale: Locale, key: string, options?: Intl.NumberFormatOptions): Intl.NumberFormat {
  const id = `${locale}:${key}`
  const hit = numberCache.get(id)
  if (hit) return hit
  const created = new Intl.NumberFormat(locale, options)
  numberCache.set(id, created)
  return created
}

function cachedDate(locale: Locale, key: string, options: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  const id = `${locale}:${key}`
  const hit = dateCache.get(id)
  if (hit) return hit
  const created = new Intl.DateTimeFormat(locale, options)
  dateCache.set(id, created)
  return created
}

export function toDate(apiTime: number): Date {
  return new Date(apiTime * API_TIME_UNIT_MS)
}

export function toApiTime(date: Date): number {
  return Math.floor(date.getTime() / API_TIME_UNIT_MS)
}

export function formatBytes(bytes: number, locale: Locale): string {
  let value = Math.max(0, bytes)
  let unit = 0
  while (value >= 1000 && unit < BYTE_UNITS.length - 1) {
    value /= 1000
    unit += 1
  }
  const digits = unit === 0 || value >= 100 ? 0 : 1
  if (unit === 0) return `${cachedNumber(locale, 'plain').format(value)} B`
  const unitName = BYTE_UNITS[unit] ?? 'byte'
  return cachedNumber(locale, `b:${unitName}:${digits}`, {
    style: 'unit',
    unit: unitName,
    unitDisplay: 'short',
    maximumFractionDigits: digits,
  }).format(value)
}

function formatNumber(value: number, locale: Locale): string {
  return cachedNumber(locale, 'plain').format(value)
}

export function formatPercent(fraction: number, locale: Locale): string {
  return cachedNumber(locale, 'pct', { style: 'percent', maximumFractionDigits: 0 }).format(fraction)
}

export function formatDate(apiTime: number, locale: Locale): string {
  return cachedDate(locale, 'date', { dateStyle: 'medium' }).format(toDate(apiTime))
}

export function formatDateTime(apiTime: number, locale: Locale): string {
  return cachedDate(locale, 'dt', { dateStyle: 'medium', timeStyle: 'short' }).format(toDate(apiTime))
}

export function formatModified(apiTime: number, locale: Locale, now: Date = new Date()): string {
  const date = toDate(apiTime)
  if (date.toDateString() === now.toDateString()) {
    return cachedDate(locale, 'time', { timeStyle: 'short' }).format(date)
  }
  if (date.getFullYear() === now.getFullYear()) {
    return cachedDate(locale, 'md', { day: 'numeric', month: 'short' }).format(date)
  }
  return cachedDate(locale, 'mdy', { day: 'numeric', month: 'short', year: 'numeric' }).format(date)
}

function formatList(items: string[], locale: Locale): string {
  let fmt = listCache.get(locale)
  if (!fmt) {
    fmt = new Intl.ListFormat(locale, { style: 'long', type: 'conjunction' })
    listCache.set(locale, fmt)
  }
  return fmt.format(items)
}

export type Formatter = {
  bytes: (value: number) => string
  number: (value: number) => string
  percent: (fraction: number) => string
  date: (apiTime: number) => string
  dateTime: (apiTime: number) => string
  modified: (apiTime: number) => string
  list: (items: string[]) => string
}

export function formatterFor(locale: Locale): Formatter {
  const cached = formatterCache.get(locale)
  if (cached) return cached
  const created: Formatter = {
    bytes: (value) => formatBytes(value, locale),
    number: (value) => formatNumber(value, locale),
    percent: (fraction) => formatPercent(fraction, locale),
    date: (apiTime) => formatDate(apiTime, locale),
    dateTime: (apiTime) => formatDateTime(apiTime, locale),
    modified: (apiTime) => formatModified(apiTime, locale),
    list: (items) => formatList(items, locale),
  }
  formatterCache.set(locale, created)
  return created
}
