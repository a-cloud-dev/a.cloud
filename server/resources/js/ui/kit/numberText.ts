import type { DateLocale } from './dateText'

const LENGTHS: Readonly<Record<string, number>> = { mm: 72 / 25.4, cm: 72 / 2.54, in: 72, pt: 1 }
const DIGITS_OF_LENGTHS = 4
const DIGITS = 10
const NEAR = 1e-6

export const isLength = (unit: string | undefined): unit is string => unit !== undefined && Object.hasOwn(LENGTHS, unit)

export const roundTo = (value: number, unit?: string): number => Number(value.toFixed(isLength(unit) ? DIGITS_OF_LENGTHS : DIGITS))

export const formatNumberText = (value: number, locale: DateLocale, unit?: string): string => roundTo(value, unit).toLocaleString(locale, { useGrouping: false, maximumFractionDigits: DIGITS })

const GROUPED: Record<DateLocale, RegExp> = { de: /^[1-9]\d{0,2}(\.\d{3})+(,\d+)?$/, en: /^[1-9]\d{0,2}(,\d{3})+(\.\d+)?$/ }
const GROUP: Record<DateLocale, string> = { de: '.', en: ',' }

function digitsOf(text: string, locale: DateLocale): number | null {
  const plain = GROUPED[locale].test(text) ? text.replaceAll(GROUP[locale], '') : text
  return /^(\d+[.,]?\d*|[.,]\d+)$/.test(plain) ? Number(plain.replace(',', '.')) : null
}

function factorOf(typed: string, unit: string | undefined): number | null {
  if (typed === '' || typed === unit?.toLowerCase()) return 1
  const from = LENGTHS[typed === '"' ? 'in' : typed]
  const to = isLength(unit) ? LENGTHS[unit] : undefined
  return from === undefined || to === undefined ? null : from / to
}

export function parseNumberText(text: string, locale: DateLocale, unit?: string): number | null {
  const found = /^([-−]?)\s*([\d.,]+)\s*([^\d\s].*)?$/.exec(text.trim())
  if (!found) return null
  const amount = digitsOf(found[2] ?? '', locale)
  const factor = factorOf((found[3] ?? '').toLowerCase(), unit)
  if (amount === null || factor === null) return null
  return roundTo((found[1] ? -amount : amount) * factor, unit)
}

export function isStep(value: number, step: number, from: number): boolean {
  const steps = (value - from) / step
  return Math.abs(steps - Math.round(steps)) < NEAR
}
