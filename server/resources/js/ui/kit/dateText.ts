export type DateLocale = 'de' | 'en'

export type Ymd = { year: number; month: number; day: number }

const PATTERN: Record<DateLocale, RegExp> = {
  de: /^(\d{1,2})\.(\d{1,2})\.(\d{4})$/,
  en: /^(\d{1,2})\/(\d{1,2})\/(\d{4})$/,
}

function valid({ year, month, day }: Ymd): boolean {
  const date = new Date(Date.UTC(year, month - 1, day))
  return date.getUTCFullYear() === year && date.getUTCMonth() === month - 1 && date.getUTCDate() === day
}

export function formatDateText(value: Ymd, locale: DateLocale): string {
  const day = String(value.day).padStart(2, '0')
  const month = String(value.month).padStart(2, '0')
  return locale === 'de' ? `${day}.${month}.${value.year}` : `${month}/${day}/${value.year}`
}

export function parseDateText(text: string, locale: DateLocale): Ymd | null {
  const found = PATTERN[locale].exec(text.trim())
  if (!found) return null
  const first = Number(found[1])
  const second = Number(found[2])
  const year = Number(found[3])
  const result = locale === 'de' ? { year, month: second, day: first } : { year, month: first, day: second }
  return valid(result) ? result : null
}

export function formatTimeText(minutes: number): string {
  return `${String(Math.floor(minutes / 60)).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`
}

export type Clock = 'auto' | '12' | '24'

const isTwelve = (locale: DateLocale, clock: Clock) => (clock === 'auto' ? locale === 'en' : clock === '12')

export function formatClockText(minutes: number, locale: DateLocale, clock: Clock = 'auto'): string {
  if (!isTwelve(locale, clock)) return formatTimeText(minutes)
  const hour = Math.floor(minutes / 60)
  return `${hour % 12 || 12}:${String(minutes % 60).padStart(2, '0')} ${hour < 12 ? 'AM' : 'PM'}`
}

export function parseTimeText(text: string): number | null {
  const found = /^(\d{1,2})[:.]?(\d{2})?\s*(?:([ap])\.?m?\.?)?$/i.exec(text.trim())
  if (!found) return null
  const half = found[3]?.toLowerCase()
  const told = Number(found[1])
  if (half && (told < 1 || told > 12)) return null
  const hours = half ? (told % 12) + (half === 'p' ? 12 : 0) : told
  const minutes = Number(found[2] ?? 0)
  return hours < 24 && minutes < 60 ? hours * 60 + minutes : null
}

export function isoOf(value: Ymd): string {
  return `${value.year}-${String(value.month).padStart(2, '0')}-${String(value.day).padStart(2, '0')}`
}

export function ymdOfIso(iso: string): Ymd | null {
  const found = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso)
  if (!found) return null
  const result = { year: Number(found[1]), month: Number(found[2]), day: Number(found[3]) }
  return valid(result) ? result : null
}
