import { describe, expect, test } from 'vitest'
import fc from 'fast-check'
import { Temporal } from '@/ui/schedule/temporal'
import { insideWorkingHours, overlapStatus, reportFor, suggestSlots } from './availability'
import type { BusyInterval, Person } from './model'
import { MS_HOUR, MS_MINUTE, parseLocal, zoneTable } from './time'

const OFFICE = { 1: [[540, 1020]], 2: [[540, 1020]], 3: [[540, 1020]], 4: [[540, 1020]], 5: [[540, 1020]] } as const

function person(id: string, timeZone: string): Person {
  return { id, name: id, email: `${id}@x`, timeZone, workingHours: OFFICE, hue: 200 }
}

const at = (text: string) => zoneTable('Europe/Berlin').localToInstant(parseLocal(text))

describe('availability', () => {
  test('working hours are evaluated in each persons own zone', () => {
    const tokyo = person('mei', 'Asia/Tokyo')
    expect(insideWorkingHours(tokyo, at('2026-12-16T02:00:00'), at('2026-12-16T03:00:00'))).toBe(true)
    expect(insideWorkingHours(tokyo, at('2026-12-16T10:00:00'), at('2026-12-16T11:00:00'))).toBe(false)
  })

  test('local minute in the report matches Temporal', () => {
    fc.assert(
      fc.property(fc.constantFrom('Asia/Tokyo', 'America/New_York', 'Asia/Kolkata', 'Europe/Berlin'), fc.integer({ min: 1_767_225_600_000, max: 1_798_761_600_000 }), (zone, ms) => {
        const report = reportFor(person('p', zone), [], ms, ms + MS_HOUR)
        const zoned = Temporal.Instant.fromEpochMilliseconds(ms).toZonedDateTimeISO(zone)
        expect(report.localMinute).toBeCloseTo(zoned.hour * 60 + zoned.minute + zoned.second / 60 + zoned.millisecond / 60000, 3)
      }),
      { numRuns: 100 },
    )
  })

  test('overlap status finds busy and tentative intervals', () => {
    const busy: BusyInterval[] = [
      { start: 100, end: 200, status: 'tentative' },
      { start: 300, end: 400, status: 'busy' },
    ]
    expect(overlapStatus(busy, 0, 100)).toBe('free')
    expect(overlapStatus(busy, 150, 250)).toBe('tentative')
    expect(overlapStatus(busy, 150, 350)).toBe('busy')
    expect(overlapStatus(busy, 400, 500)).toBe('free')
  })

  test('suggestions never collide with anybody and are deterministic', () => {
    const people = [person('ben', 'Europe/Berlin'), person('mei', 'Asia/Tokyo'), person('sam', 'America/New_York')]
    fc.assert(
      fc.property(
        fc.array(fc.record({ who: fc.constantFrom('ben', 'mei', 'sam'), start: fc.integer({ min: 0, max: 24 * 14 * 2 }), length: fc.integer({ min: 1, max: 8 }) }), { maxLength: 40 }),
        (rows) => {
          const from = at('2026-12-16T00:00:00')
          const busy = new Map<string, BusyInterval[]>()
          for (const row of rows) {
            const list = busy.get(row.who) ?? []
            list.push({ start: from + row.start * 30 * MS_MINUTE, end: from + (row.start + row.length) * 30 * MS_MINUTE, status: 'busy' })
            busy.set(row.who, list)
          }
          busy.forEach((list) => list.sort((a, b) => a.start - b.start))
          const options = { fromMs: from, toMs: from + 14 * 24 * MS_HOUR, durationMinutes: 60, stepMinutes: 30, limit: 6, organizerZone: 'Europe/Berlin', allowOutsideHours: false }
          const first = suggestSlots(people, busy, options)
          expect(suggestSlots(people, busy, options)).toEqual(first)
          expect(first.length).toBeLessThanOrEqual(6)
          for (const suggestion of first) {
            for (const p of people) {
              expect(overlapStatus(busy.get(p.id) ?? [], suggestion.startMs, suggestion.endMs)).toBe('free')
              expect(insideWorkingHours(p, suggestion.startMs, suggestion.endMs)).toBe(true)
            }
          }
        },
      ),
      { numRuns: 60 },
    )
  })

  test('Berlin, Tokyo and New York have almost no common working hours, so the result may be empty but never wrong', () => {
    const people = [person('ben', 'Europe/Berlin'), person('mei', 'Asia/Tokyo'), person('sam', 'America/New_York')]
    const from = at('2026-12-16T00:00:00')
    const strict = suggestSlots(people, new Map(), { fromMs: from, toMs: from + 7 * 24 * MS_HOUR, durationMinutes: 30, stepMinutes: 30, limit: 6, organizerZone: 'Europe/Berlin', allowOutsideHours: false })
    expect(strict).toHaveLength(0)
    const relaxed = suggestSlots(people, new Map(), { fromMs: from, toMs: from + 7 * 24 * MS_HOUR, durationMinutes: 30, stepMinutes: 30, limit: 6, organizerZone: 'Europe/Berlin', allowOutsideHours: true })
    expect(relaxed.length).toBeGreaterThan(0)
    expect(relaxed.every((s) => !s.everyoneFree)).toBe(true)
  })
})
