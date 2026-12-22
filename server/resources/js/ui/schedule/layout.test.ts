import { describe, expect, test } from 'vitest'
import fc from 'fast-check'
import { itemOf, type Item } from './items'
import { dayOfIso, formatLocalDate, MS_DAY, MS_HOUR, MS_MINUTE, zoneTable } from './time'
import { packColumns, type PackItem } from './columns'
import { dayShape } from './day'
import { layoutMonthWeek } from './month'
import { packBars } from './bars'
import { layoutDay } from './dayLayout'

const itemsArb = fc
  .array(fc.record({ start: fc.integer({ min: 0, max: 1400 }), length: fc.integer({ min: 0, max: 300 }) }), { minLength: 0, maxLength: 40 })
  .map((rows) => rows.map((row, index): PackItem => ({ id: `e${index}`, start: row.start, end: Math.min(1440, row.start + row.length) })))

const MIN = 15

const localMs = (date: string, hour = 0, minute = 0) => dayOfIso(date) * MS_DAY + hour * MS_HOUR + minute * MS_MINUTE

function item(key: string, startMs: number, endMs: number, { zone = 'UTC', allDay = false }: { zone?: string; allDay?: boolean } = {}): Item {
  const text = (ms: number) => (allDay ? formatLocalDate(Math.floor(ms / MS_DAY)) : new Date(ms).toISOString())
  const made = itemOf({ key, title: key, start: text(startMs), end: text(endMs), allDay, color: 'blue', state: 'firm', editable: true }, zone)
  if (!made) throw new Error('an invalid span')
  return made
}

function effective(item: PackItem) {
  return { start: item.start, end: Math.max(item.end, item.start + MIN) }
}

describe('column packing', () => {
  test('every item is placed exactly once inside its cluster width', () => {
    fc.assert(
      fc.property(itemsArb, (items) => {
        const placements = packColumns(items, MIN)
        expect(placements.map((p) => p.id).sort()).toEqual(items.map((i) => i.id).sort())
        for (const p of placements) {
          expect(p.span).toBeGreaterThanOrEqual(1)
          expect(p.column + p.span).toBeLessThanOrEqual(p.columns)
        }
      }),
    )
  })

  test('overlapping items never share a column', () => {
    fc.assert(
      fc.property(itemsArb, (items) => {
        const placements = new Map(packColumns(items, MIN).map((p) => [p.id, p]))
        for (const a of items) {
          for (const b of items) {
            if (a.id >= b.id) continue
            const ea = effective(a)
            const eb = effective(b)
            if (!(ea.start < eb.end && eb.start < ea.end)) continue
            const pa = placements.get(a.id)
            const pb = placements.get(b.id)
            if (!pa || !pb) throw new Error('missing placement')
            const disjoint = pa.column + pa.span <= pb.column || pb.column + pb.span <= pa.column
            expect(disjoint).toBe(true)
          }
        }
      }),
      { numRuns: 300 },
    )
  })

  test('result does not depend on input order', () => {
    fc.assert(
      fc.property(itemsArb, fc.integer(), (items, seed) => {
        const shuffled = [...items].sort((a, b) => ((a.start * 31 + seed) % 7) - ((b.start * 31 + seed) % 7) || a.id.localeCompare(b.id))
        const key = (list: PackItem[]) => packColumns(list, MIN).sort((a, b) => a.id.localeCompare(b.id))
        expect(key(shuffled)).toEqual(key(items))
      }),
    )
  })

  test('an unrelated event elsewhere in the day changes nobody else', () => {
    fc.assert(
      fc.property(itemsArb, (items) => {
        const early = items.filter((item) => item.end < 1000).map((item) => ({ ...item, end: Math.min(item.end, 900), start: Math.min(item.start, 899) }))
        const base = packColumns(early, MIN)
        const withLate = packColumns([...early, { id: 'late', start: 1100, end: 1200 }], MIN).filter((p) => p.id !== 'late')
        const sort = (list: typeof base) => [...list].sort((a, b) => a.id.localeCompare(b.id))
        expect(sort(withLate)).toEqual(sort(base))
      }),
    )
  })

  test('a lone event after a busy cluster uses the full width', () => {
    const items: PackItem[] = [
      { id: 'a', start: 540, end: 600 },
      { id: 'b', start: 540, end: 600 },
      { id: 'c', start: 540, end: 600 },
      { id: 'd', start: 700, end: 760 },
    ]
    const d = packColumns(items, MIN).find((p) => p.id === 'd')
    expect(d).toEqual({ id: 'd', column: 0, columns: 1, span: 1 })
  })

  test('widening: an event expands over free columns to its right', () => {
    const items: PackItem[] = [
      { id: 'long', start: 540, end: 720 },
      { id: 'x', start: 540, end: 600 },
      { id: 'y', start: 600, end: 660 },
    ]
    const placed = new Map(packColumns(items, MIN).map((p) => [p.id, p]))
    expect(placed.get('long')).toMatchObject({ column: 0, span: 1 })
    expect(placed.get('y')?.span).toBe(1)
    expect(placed.get('x')?.columns).toBe(2)
  })

  test('eight overlapping events get eight columns, very short ones stay apart', () => {
    const items = Array.from({ length: 8 }, (_, i): PackItem => ({ id: `e${i}`, start: 600, end: 600 + (i % 2 === 0 ? 5 : 60) }))
    const placements = packColumns(items, MIN)
    expect(new Set(placements.map((p) => p.column)).size).toBe(8)
  })
})

describe('days with daylight saving', () => {
  test('Berlin spring and autumn days have 23 and 25 hours with a marked irregular hour', () => {
    const spring = dayShape('Europe/Berlin', dayOfIso('2026-03-29'))
    const autumn = dayShape('Europe/Berlin', dayOfIso('2026-10-25'))
    expect(spring.lengthMinutes).toBe(23 * 60)
    expect(spring.irregular).toEqual({ kind: 'gap', fromMinute: 120, toMinute: 180 })
    expect(autumn.lengthMinutes).toBe(25 * 60)
    expect(autumn.irregular).toEqual({ kind: 'fold', fromMinute: 120, toMinute: 180 })
    expect(dayShape('Europe/Berlin', dayOfIso('2026-06-01')).irregular).toBeNull()
  })

  test('an event across the gap is drawn in wall clock minutes', () => {
    const table = zoneTable('Europe/Berlin')
    const start = table.localToInstant(localMs('2026-03-29', 1, 30))
    const end = table.localToInstant(localMs('2026-03-29', 3, 30))
    expect((end - start) / MS_MINUTE).toBe(60)
    const entry = item('gap', start, end, { zone: 'Europe/Berlin' })
    const layout = layoutDay([entry], 'Europe/Berlin', dayOfIso('2026-03-29'), 15)
    expect(layout.blocks).toHaveLength(1)
    expect(layout.blocks[0]).toMatchObject({ startMinute: 90, endMinute: 210 })
  })

  test('an event across midnight is split into two continuing blocks', () => {
    const day = dayOfIso('2026-12-15')
    const start = day * MS_DAY + 22 * MS_HOUR
    const entry = item('night', start, start + 4 * MS_HOUR)
    const first = layoutDay([entry], 'UTC', day, 15).blocks[0]
    const second = layoutDay([entry], 'UTC', day + 1, 15).blocks[0]
    expect(first).toMatchObject({ startMinute: 1320, endMinute: 1440, continuesAfter: true, continuesBefore: false })
    expect(second).toMatchObject({ startMinute: 0, endMinute: 120, continuesBefore: true, continuesAfter: false })
  })
})

const WEEK = dayOfIso('2026-12-14')

const rowArb = fc.record({
  start: fc.integer({ min: 0, max: 7 * 24 * 2 - 1 }),
  length: fc.integer({ min: 0, max: 24 * 2 * 9 }),
  allDay: fc.boolean(),
})

type Row = { start: number; length: number; allDay: boolean }

function withIds(rows: Row[]) {
  return rows.map(({ start, length, allDay }, index) => {
    const startMs = WEEK * MS_DAY + start * 30 * MS_MINUTE
    return item(`id${index}`, startMs, startMs + (allDay ? Math.max(1, Math.ceil(length / 48)) * MS_DAY : length * 30 * MS_MINUTE), { allDay })
  })
}

describe('month layout', () => {
  test('per day drawn plus hidden equals the real count, nothing is drawn twice', () => {
    fc.assert(
      fc.property(fc.array(rowArb, { maxLength: 60 }), fc.integer({ min: 1, max: 6 }), (raw, capacity) => {
        const list = withIds(raw)
        const week = layoutMonthWeek(list, WEEK, capacity)
        for (let column = 0; column < 7; column += 1) {
          const day = WEEK + column
          const expected = list.filter((o) => o.startDay <= day && o.endDay > day).length
          expect(week.totals[column]).toBe(expected)
          const drawnBars = week.bars.filter((b) => b.fromColumn <= column && b.toColumn >= column).map((b) => b.item.key)
          const drawnLines = week.lines.filter((l) => l.column === column).map((l) => l.item.key)
          const all = [...drawnBars, ...drawnLines]
          expect(new Set(all).size).toBe(all.length)
          expect(all.length + (week.more[column] ?? 0)).toBe(expected)
          const lanes = [
            ...week.bars.filter((b) => b.fromColumn <= column && b.toColumn >= column).map((b) => b.lane),
            ...week.lines.filter((l) => l.column === column).map((l) => l.lane),
          ]
          expect(new Set(lanes).size).toBe(lanes.length)
          expect(Math.max(-1, ...lanes)).toBeLessThan(capacity)
        }
      }),
      { numRuns: 300 },
    )
  })

  test('a week with three weeks long all-day bars shows them clipped with continuation flags', () => {
    const start = (WEEK - 7) * MS_DAY
    const bar = item('trip', start, start + 21 * MS_DAY, { allDay: true })
    const week = layoutMonthWeek([bar], WEEK, 4)
    expect(week.bars).toHaveLength(1)
    expect(week.bars[0]).toMatchObject({ fromColumn: 0, toColumn: 6, continuesBefore: true, continuesAfter: true })
  })

  test('shows +N more with the right N', () => {
    const base = WEEK * MS_DAY + 9 * MS_HOUR
    const list = Array.from({ length: 7 }, (_, i) => item(`t${i}`, base + i * MS_MINUTE * 5, base + i * MS_MINUTE * 5 + MS_HOUR))
    const week = layoutMonthWeek(list, WEEK, 4)
    expect(week.more[0]).toBe(4)
    expect(week.lines.filter((l) => l.column === 0)).toHaveLength(3)
  })
})

describe('bar lanes', () => {
  test('bars that overlap in days never share a lane', () => {
    fc.assert(
      fc.property(fc.array(rowArb, { maxLength: 30 }), (raw) => {
        const segments = packBars(withIds(raw), WEEK, WEEK + 7)
        for (const a of segments) {
          for (const b of segments) {
            if (a === b) continue
            if (a.startDay < b.endDay && b.startDay < a.endDay) expect(a.lane).not.toBe(b.lane)
          }
        }
      }),
    )
  })
})

describe('time grid layout', () => {
  test('no timed event is lost and none is drawn twice per day', () => {
    fc.assert(
      fc.property(fc.array(rowArb, { maxLength: 60 }), (raw) => {
        const list = withIds(raw).filter((o) => !o.allDay && o.endMs - o.startMs < MS_DAY)
        for (let column = 0; column < 7; column += 1) {
          const day = WEEK + column
          const blocks = layoutDay(list, 'UTC', day, 15).blocks.map((b) => b.item.key)
          const expected = list.filter((o) => o.startDay <= day && o.endDay > day).map((o) => o.key)
          expect([...blocks].sort()).toEqual([...expected].sort())
        }
      }),
      { numRuns: 200 },
    )
  })
})
