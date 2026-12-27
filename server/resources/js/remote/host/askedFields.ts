import type { Locale } from '@/i18n'
import { formatNumberText, isLength, isStep, parseNumberText } from '@/ui/kit/numberText'
import type { FieldAsked } from '../surface/protocol.ts'

export type Draft = string | boolean | null
type FieldFault = { reason: 'required' | 'number' | 'min' | 'max' | 'step' | 'format'; limit?: string }
type Read = { value: string | number | boolean | null } | { fault: FieldFault }

const HEX = /^#?([0-9a-f]{6})$/i

export const colourOf = (text: string): string | null => {
  const hex = HEX.exec(text.trim())?.[1]
  return hex === undefined ? null : `#${hex.toLowerCase()}`
}

function givenOf({ kind, value, options }: FieldAsked): string | number | boolean | null {
  if (value === null) return null
  if (kind === 'checkbox') return value === true
  if (kind === 'number') return typeof value === 'number' ? value : null
  if (kind === 'select') return String(value ?? options?.[0]?.value ?? '')
  return value === undefined ? '' : String(value)
}

export function draftOf(field: FieldAsked, locale: Locale): Draft {
  const given = givenOf(field)
  if (typeof given === 'number') return formatNumberText(given, locale, field.unit)
  return given === null && field.value !== null ? '' : given
}

function readNumber(field: FieldAsked, text: string, locale: Locale): Read {
  const { unit, least, most, step = 1 } = field
  const value = parseNumberText(text, locale, unit)
  const say = (limit: number) => [formatNumberText(limit, locale), unit].filter(Boolean).join(' ')
  if (value === null) return { fault: { reason: 'number' } }
  if (least !== undefined && value < least) return { fault: { reason: 'min', limit: say(least) } }
  if (most !== undefined && value > most) return { fault: { reason: 'max', limit: say(most) } }
  if (!field.between && !isLength(unit) && !isStep(value, step, least ?? 0)) return { fault: { reason: 'step', limit: say(step) } }
  return { value }
}

export function readField(field: FieldAsked, draft: Draft, touched: boolean, locale: Locale): Read {
  if (field.required && draft === '') return { fault: { reason: 'required' } }
  if (!touched) return { value: givenOf(field) }
  if (typeof draft !== 'string') return { value: draft }
  if (field.kind === 'number') return draft.trim() === '' ? { value: null } : readNumber(field, draft, locale)
  if (field.kind !== 'colour' || draft.trim() === '') return { value: draft }
  const colour = colourOf(draft)
  return colour === null ? { fault: { reason: 'format' } } : { value: colour }
}
