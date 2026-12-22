import { describe, expect, test } from 'vitest'
import fc from 'fast-check'
import { Temporal } from '@/ui/schedule/temporal'
import {
  addMonthsToDay,
  dayOfYmd,
  formatDuration,
  formatLocal,
  isoWeekNumber,
  isoWeekday,
  MS_DAY,
  MS_HOUR,
  parseDuration,
  parseLocal,
  startOfWeekDay,
  ymdOfDay,
  zoneTable,
} from './time'

const ZONES = [
  'UTC',
  'Europe/Berlin',
  'America/New_York',
  'Asia/Kolkata',
  'Australia/Sydney',
  'Pacific/Auckland',
  'America/Sao_Paulo',
  'Asia/Tokyo',
  'Europe/London',
  'Australia/Lord_Howe',
  'Asia/Kathmandu',
]

describe('zone offsets', () => {
  test('agree with Temporal for random instants in many zones', () => {
    fc.assert(
      fc.property(fc.constantFrom(...ZONES), fc.integer({ min: Date.UTC(1995, 0, 1), max: Date.UTC(2060, 0, 1) }), (zone, ms) => {
        const expected = Temporal.Instant.fromEpochMilliseconds(ms).toZonedDateTimeISO(zone).offsetNanoseconds / 1e6
        expect(zoneTable(zone).offsetAt(ms)).toBe(expected)
      }),
      { numRuns: 300 },
    )
  })

  test('local to instant agrees with Temporal compatible disambiguation', () => {
    fc.assert(
      fc.property(fc.constantFrom(...ZONES), fc.integer({ min: Date.UTC(2005, 0, 1), max: Date.UTC(2045, 0, 1) }), (zone, ms) => {
        const local = Math.floor(ms / 60_000) * 60_000
        const plain = Temporal.PlainDateTime.from(formatLocal(local))
        const expected = plain.toZonedDateTime(zone, { disambiguation: 'compatible' }).epochMilliseconds
        expect(zoneTable(zone).localToInstant(local)).toBe(expected)
      }),
      { numRuns: 300 },
    )
  })

  test('Berlin has 23 and 25 hour days around the changes of 2026', () => {
    const berlin = zoneTable('Europe/Berlin')
    const length = (date: string) => {
      const day = parseLocal(`${date}T00:00:00`) / MS_DAY
      return (berlin.localToInstant((day + 1) * MS_DAY) - berlin.localToInstant(day * MS_DAY)) / MS_HOUR
    }
    expect(length('2026-03-29')).toBe(23)
    expect(length('2026-10-25')).toBe(25)
    expect(length('2026-06-10')).toBe(24)
  })

  test('gap and fold are detected', () => {
    const berlin = zoneTable('Europe/Berlin')
    expect(berlin.isGap(parseLocal('2026-03-29T02:30:00'))).toBe(true)
    expect(berlin.isAmbiguous(parseLocal('2026-10-25T02:30:00'))).toBe(true)
    expect(berlin.isGap(parseLocal('2026-03-29T03:30:00'))).toBe(false)
  })

  test('far future and past extend the table', () => {
    const berlin = zoneTable('Europe/Berlin')
    expect(berlin.offsetAt(Date.UTC(2090, 6, 1))).toBe(2 * MS_HOUR)
    expect(berlin.offsetAt(Date.UTC(1980, 0, 1))).toBe(MS_HOUR)
  })
})

describe('day maths', () => {
  test('ISO weekday and week number match Temporal', () => {
    fc.assert(
      fc.property(fc.integer({ min: -20000, max: 40000 }), (day) => {
        const date = Temporal.PlainDate.from(new Date(day * MS_DAY).toISOString().slice(0, 10))
        expect(isoWeekday(day)).toBe(date.dayOfWeek)
        expect(isoWeekNumber(day)).toBe(date.weekOfYear)
      }),
      { numRuns: 500 },
    )
  })

  test('ymd round trip and month clamping', () => {
    fc.assert(
      fc.property(fc.integer({ min: -20000, max: 40000 }), (day) => {
        const { year, month, day: dom } = ymdOfDay(day)
        expect(dayOfYmd(year, month, dom)).toBe(day)
      }),
    )
    const jan31 = dayOfYmd(2026, 1, 31)
    expect(ymdOfDay(addMonthsToDay(jan31, 1))).toEqual({ year: 2026, month: 2, day: 28 })
  })

  test('week start respects the locale', () => {
    const wednesday = dayOfYmd(2026, 12, 16)
    expect(ymdOfDay(startOfWeekDay(wednesday, 1)).day).toBe(14)
    expect(ymdOfDay(startOfWeekDay(wednesday, 7)).day).toBe(13)
  })

  test('durations round trip', () => {
    fc.assert(
      fc.property(fc.integer({ min: 0, max: 40 }), fc.integer({ min: 0, max: 100_000 }), (days, minutes) => {
        const duration = { days, ms: minutes * 60_000 }
        expect(parseDuration(formatDuration(duration))).toEqual(duration)
      }),
    )
    expect(parseDuration('P1DT2H30M')).toEqual({ days: 1, ms: 9_000_000 })
    expect(parseDuration('P2W')).toEqual({ days: 14, ms: 0 })
  })
})
