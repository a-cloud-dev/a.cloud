import type { Locale } from './detect'
import { formatDate, formatDateTime } from './format'

export type MomentShown = 'date' | 'time' | 'datetime' | 'relative'

const DAY_MS = 86_400_000
const HOUR_MS = 3_600_000
const MINUTE_MS = 60_000
const FARTHEST_DAY = 30

const CLOCK = /^(\d{2}):(\d{2})$/
const DAY = /^\d{4}-\d{2}-\d{2}$/

const clock = (at: Date, locale: Locale, timeZone?: string) => new Intl.DateTimeFormat(locale, { timeStyle: 'short', timeZone }).format(at)

const plainDay = (at: Date, locale: Locale) => new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeZone: 'UTC' }).format(at)

const relative = (value: number, unit: Intl.RelativeTimeFormatUnit, locale: Locale) => new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(value, unit)

const zoned = (value: string) => {
  const text = value.replace(' ', 'T')
  if (/[+-]\d{2}$/.test(text)) return `${text}:00`
  return /(Z|[+-]\d{2}:?\d{2})$/.test(text) ? text : `${text}Z`
}

const dayNumber = (year: number, month: number, day: number) => Math.round(Date.UTC(year, month, day) / DAY_MS)

const localDay = (at: Date) => dayNumber(at.getFullYear(), at.getMonth(), at.getDate())

function dayShown(value: string, show: MomentShown, locale: Locale, now: Date): string {
  const at = new Date(`${value}T00:00:00Z`)
  if (show !== 'relative') return plainDay(at, locale)
  const days = Math.round(at.getTime() / DAY_MS) - localDay(now)
  return Math.abs(days) > FARTHEST_DAY ? plainDay(at, locale) : relative(days, 'day', locale)
}

function since(at: Date, locale: Locale, now: Date): string {
  const passed = at.getTime() - now.getTime()
  if (Math.abs(passed) < MINUTE_MS) return relative(0, 'second', locale)
  if (Math.abs(passed) < HOUR_MS) return relative(Math.trunc(passed / MINUTE_MS), 'minute', locale)
  if (Math.abs(passed) < DAY_MS) return relative(Math.trunc(passed / HOUR_MS), 'hour', locale)
  const days = localDay(at) - localDay(now)
  return Math.abs(days) > FARTHEST_DAY ? formatDate(at.getTime() / 1000, locale) : relative(days, 'day', locale)
}

export function formatMoment(value: string | number, show: MomentShown, locale: Locale, now: Date = new Date()): string {
  if (typeof value === 'string') {
    const time = CLOCK.exec(value)
    if (time) return clock(new Date(Date.UTC(2000, 0, 1, Number(time[1]), Number(time[2]))), locale, 'UTC')
    if (DAY.test(value)) return dayShown(value, show, locale, now)
  }
  const at = typeof value === 'number' ? new Date(value * 1000) : new Date(zoned(value))
  if (show === 'relative') return since(at, locale, now)
  if (show === 'time') return clock(at, locale)
  return show === 'datetime' ? formatDateTime(at.getTime() / 1000, locale) : formatDate(at.getTime() / 1000, locale)
}
