import { isActiveHref } from '@/href'
import { dataImageAllowed } from '../paste/styleFilter'
import { MAX_REFERENCE_LENGTH, MAX_UPLOAD_BYTES } from './limits'

export type Check = (value: unknown) => boolean
export type Bag = Record<string, unknown>

const LARGEST = 10_000
const CONTROL = /\p{Cc}/u

export const isBag = (value: unknown): value is Bag => typeof value === 'object' && value !== null && !Array.isArray(value)

export const text: Check = (value) => typeof value === 'string'
export const flag: Check = (value) => typeof value === 'boolean'
export const none: Check = (value) => value === null
export const number: Check = (value) => typeof value === 'number' && Number.isFinite(value) && Math.abs(value) <= LARGEST
export const matching = (pattern: RegExp): Check => (value) => typeof value === 'string' && pattern.test(value)
export const oneOf = (...allowed: readonly unknown[]): Check => (value) => allowed.includes(value)
export const optional = (check: Check): Check => (value) => value === null || value === undefined || check(value)
export const listOf = (check: Check, longest: number): Check => (value) => Array.isArray(value) && value.length <= longest && value.every(check)
export const whole = (lowest: number, highest: number): Check => (value) => typeof value === 'number' && Number.isSafeInteger(value) && value >= lowest && value <= highest

export function shape(fields: Readonly<Record<string, Check>>): Check {
  return (value) => isBag(value) && Object.keys(value).every((key) => Object.hasOwn(fields, key)) && Object.entries(fields).every(([key, check]) => value[key] === undefined || check(value[key]))
}

export const identifier = optional(matching(/^[\w:.-]{0,80}$/))
export const color = matching(/^#[0-9a-f]{6}$/i)
export const fontName = matching(/^[^\p{Cc}\\'"<>{};]{0,100}$/u)
export const href: Check = (value) => typeof value === 'string' && !CONTROL.test(value) && isActiveHref(value)

export function isImageReference(value: unknown): boolean {
  if (typeof value !== 'string') return false
  return dataImageAllowed(value, MAX_UPLOAD_BYTES) || (value.length <= MAX_REFERENCE_LENGTH && !CONTROL.test(value))
}
