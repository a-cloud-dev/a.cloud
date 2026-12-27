import { describe, expect, test } from 'vitest'
import { formatMoment } from '@a-cloud/ui/moment'

const now = new Date('2027-01-03T12:00:00Z')

describe('a day', () => {
  test('is written as the language writes it, the same day everywhere', () => {
    expect(formatMoment('2027-02-03', 'date', 'en', now)).toBe('Feb 3, 2027')
    expect(formatMoment('2027-02-03', 'date', 'de', now)).toBe('03.02.2027')
  })

  test('has no time to show', () => {
    expect(formatMoment('2027-02-03', 'time', 'en', now)).toBe('Feb 3, 2027')
    expect(formatMoment('2027-02-03', 'datetime', 'en', now)).toBe('Feb 3, 2027')
  })

  test('near today is said from today', () => {
    expect(formatMoment('2027-01-03', 'relative', 'en', now)).toBe('today')
    expect(formatMoment('2027-01-04', 'relative', 'de', now)).toBe('morgen')
    expect(formatMoment('2027-01-01', 'relative', 'en', now)).toBe('2 days ago')
    expect(formatMoment('2027-06-01', 'relative', 'en', now)).toBe('Jun 1, 2027')
  })
})

describe('a time and a timestamp', () => {
  test('a time of day is written as the language writes it', () => {
    expect(formatMoment('14:30', 'time', 'de', now)).toBe('14:30')
    expect(formatMoment('14:30', 'date', 'en', now)).toMatch(/^2:30\sPM$/)
  })

  test('seconds and a timestamp name the same moment', () => {
    const seconds = Date.parse('2027-01-03T11:00:00Z') / 1000
    for (const show of ['date', 'time', 'datetime', 'relative'] as const) {
      expect(formatMoment(seconds, show, 'en', now)).toBe(formatMoment('2027-01-03T11:00:00Z', show, 'en', now))
      expect(formatMoment('2027-01-03 12:00:00.5+01', show, 'en', now)).toBe(formatMoment('2027-01-03T11:00:00.5Z', show, 'en', now))
    }
  })

  test('a moment just past is said in hours and minutes', () => {
    expect(formatMoment('2027-01-03T11:00:00Z', 'relative', 'en', now)).toBe('1 hour ago')
    expect(formatMoment('2027-01-03T11:55:00Z', 'relative', 'de', now)).toBe('vor 5 Minuten')
    expect(formatMoment('2027-01-03T11:59:50Z', 'relative', 'en', now)).toBe('now')
    expect(formatMoment('2026-12-24T12:00:00Z', 'relative', 'en', now)).toBe('10 days ago')
  })

  test('a timestamp that names no zone is read as the one of the server', () => {
    expect(formatMoment('2027-01-03T11:00:00', 'datetime', 'en', now)).toBe(formatMoment('2027-01-03T11:00:00Z', 'datetime', 'en', now))
  })
})
