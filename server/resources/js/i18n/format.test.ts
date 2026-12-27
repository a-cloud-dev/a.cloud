import { describe, expect, test } from 'vitest'
import { formatModified, formatPercent, formatterFor, toApiTime, toDate } from './format'
import { detectLocale } from './detect'

describe('sizes', () => {
  test('uses decimal steps and locale separators', () => {
    expect(formatterFor('en').bytes(0)).toBe('0 B')
    expect(formatterFor('en').bytes(1536)).toBe('1.5 kB')
    expect(formatterFor('de').bytes(1536)).toBe('1,5 kB')
    expect(formatterFor('en').bytes(5e9)).toBe('5 GB')
    expect(formatterFor('en').bytes(90_009)).toBe('90 kB')
  })

  test('drops decimals for large values', () => {
    expect(formatterFor('en').bytes(250_000_000)).toBe('250 MB')
  })
})

describe('formatModified', () => {
  const now = new Date(2026, 11, 15, 18, 0)
  const at = (date: Date) => toApiTime(date)

  test('shows the time for today', () => {
    expect(formatModified(at(new Date(2026, 11, 15, 9, 5)), 'en', now)).toMatch(/9:05/)
  })

  test('shows day and month this year, with the year before', () => {
    expect(formatModified(at(new Date(2026, 2, 3)), 'en', now)).toBe('Mar 3')
    expect(formatModified(at(new Date(2025, 2, 3)), 'en', now)).toBe('Mar 3, 2025')
    expect(formatModified(at(new Date(2026, 2, 3)), 'de', now)).toBe('3. März')
  })
})

describe('helpers', () => {
  test('round trips api time', () => {
    expect(toApiTime(toDate(1_700_000_000))).toBe(1_700_000_000)
  })

  test('formats percent', () => {
    expect(formatPercent(0.256, 'en')).toBe('26%')
  })

  test('detects the locale from storage then browser', () => {
    expect(detectLocale('de', 'en-US')).toBe('de')
    expect(detectLocale(null, 'de-AT')).toBe('de')
    expect(detectLocale('xx', 'fr')).toBe('en')
  })
})
