import { describe, expect, test } from 'vitest'
import fc from 'fast-check'
import { itemOf, type Item } from './items'
import { dayOfIso, formatLocalDate, MS_DAY, MS_HOUR, MS_MINUTE, zoneTable } from './time'
import { packColumns, type PackItem, type Room } from './columns'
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
  const made = itemOf({ key, title: key, start: text(startMs), end: text(endMs), allDay, color: 'blue', state: 'firm', editable: true }, zone, 0)
  if (!made) throw new Error('an invalid span')
  return made
}

const room = (capacity: number): Room => ({ minLength: MIN, titleLength: 20, capacity })

const placedOf = (items: PackItem[], capacity = 40) => new Map(packColumns(items, room(capacity)).placements.map((placement) => [placement.id, placement]))

const same = (count: number, length: number) => Array.from({ length: count }, (_, at): PackItem => ({ id: `e${at}`, start: 600, end: 600 + length }))

describe('column packing', () => {
  test('every item is drawn or gathered exactly once and stays inside the day', () => {
    fc.assert(
      fc.property(itemsArb, fc.integer({ min: 0, max: 9 }), (items, capacity) => {
        const { placements, gathered } = packColumns(items, room(capacity))
        const ids = [...placements.map(({ id }) => id), ...gathered.flatMap((group) => group.ids)]
        expect(ids.sort()).toEqual(items.map(({ id }) => id).sort())
        for (const { left, width } of [...placements, ...gathered]) {
          expect(width).toBeGreaterThan(0)
          expect(left).toBeGreaterThanOrEqual(0)
          expect(left + width).toBeLessThanOrEqual(1 + 1e-9)
        }
      }),
    )
  })

  test('nothing drawn later lies over the title of an entry beyond its own visible edge', () => {
    fc.assert(
      fc.property(itemsArb, fc.integer({ min: 2, max: 9 }), (items, capacity) => {
        const { placements, gathered } = packColumns(items, room(capacity))
        const spans = new Map(items.map((item) => [item.id, item]))
        const drawn = [...placements.map(({ id, left, width }) => ({ left, width, start: spans.get(id)?.start ?? 0, end: Math.max(spans.get(id)?.end ?? 0, (spans.get(id)?.start ?? 0) + MIN) })), ...gathered].sort((a, b) => a.start - b.start)
        for (const [at, under] of drawn.entries()) {
          for (const over of drawn.slice(at + 1)) {
            const isTitleHit = over.start < Math.min(under.end, under.start + 20) && over.end > under.start
            if (isTitleHit) expect(over.left >= under.left + under.width - 1e-9 || over.left + over.width <= under.left + 1e-9).toBe(true)
          }
        }
      }),
      { numRuns: 300 },
    )
  })

  test('nothing that starts later lies over what gathers the hidden ones', () => {
    fc.assert(
      fc.property(itemsArb, fc.integer({ min: 2, max: 9 }), (items, capacity) => {
        const { placements, gathered } = packColumns(items, room(capacity))
        const starts = new Map(items.map(({ id, start }) => [id, start]))
        const later = [...placements.map((placement) => ({ ...placement, start: starts.get(placement.id) ?? 0 })), ...gathered]
        for (const rest of gathered) {
          expect(rest.end - rest.start).toBeGreaterThanOrEqual(MIN)
          const over = later.filter(({ start, left, width }) => start > rest.start && start < rest.end && left < rest.left + rest.width - 1e-9 && left + width > rest.left + 1e-9)
          expect(over).toEqual([])
        }
      }),
      { numRuns: 300 },
    )
  })

  test('the result does not depend on the order given', () => {
    fc.assert(
      fc.property(itemsArb, fc.integer(), (items, seed) => {
        const shuffled = [...items].sort((a, b) => ((a.start * 31 + seed) % 7) - ((b.start * 31 + seed) % 7) || a.id.localeCompare(b.id))
        expect(packColumns(shuffled, room(4))).toEqual(packColumns(items, room(4)))
      }),
    )
  })

  test('a lone entry after a busy hour has the whole width', () => {
    expect(placedOf([...same(3, 60), { id: 'd', start: 700, end: 760 }]).get('d')).toEqual({ id: 'd', left: 0, width: 1 })
  })

  test('a long entry keeps the whole width while later ones lie over its right part', () => {
    const placed = placedOf([{ id: 'long', start: 540, end: 780 }, { id: 'x', start: 600, end: 660 }, { id: 'y', start: 600, end: 660 }])
    expect(placed.get('long')).toEqual({ id: 'long', left: 0, width: 1 })
    expect(placed.get('x')).toEqual({ id: 'x', left: 0.25, width: 0.375 })
    expect(placed.get('y')).toEqual({ id: 'y', left: 0.625, width: 0.375 })
  })

  test('an entry that starts with another one takes only the room beside it', () => {
    const placed = placedOf([{ id: 'long', start: 540, end: 720 }, { id: 'x', start: 540, end: 600 }])
    expect(placed.get('long')).toMatchObject({ left: 0, width: 0.5 })
    expect(placed.get('x')).toMatchObject({ left: 0.5, width: 0.5 })
  })

  test.each([2, 3, 5, 8])('%i at once stand beside each other where there is room, short ones too', (count) => {
    for (const length of [60, 15, 0]) {
      const { placements, gathered } = packColumns(same(count, length), room(8))
      expect(gathered).toEqual([])
      expect(new Set(placements.map(({ left }) => left)).size).toBe(count)
    }
  })

  test.each([[5, 2], [8, 5]])('%i at once in a narrow day show three and gather %i', (count, rest) => {
    const { placements, gathered } = packColumns(same(count, 15), room(4))
    expect(placements).toHaveLength(3)
    expect(gathered).toEqual([{ ids: same(count, 15).slice(3).map(({ id }) => id), start: 600, end: 615, left: 0.75, width: 0.25 }])
    expect(gathered[0]?.ids).toHaveLength(rest)
  })

  test('many that start one after the other step to the right instead of being gathered', () => {
    const steps = Array.from({ length: 8 }, (_, at): PackItem => ({ id: `e${at}`, start: 540 + at * 30, end: 900 }))
    const { placements, gathered } = packColumns(steps, room(4))
    expect(gathered).toEqual([])
    expect(placements.map(({ left, width }) => left + width)).toEqual(steps.map(() => 1))
    expect(new Set(placements.map(({ left }) => left)).size).toBe(8)
    expect(placements.at(-1)?.width).toBeCloseTo(0.4)
  })

  test('one that starts under two titles lies over the right one and leaves an edge of it', () => {
    const placed = placedOf([...same(2, 180), { id: 'late', start: 660, end: 720 }])
    expect(placed.get('late')).toEqual({ id: 'late', left: 0.6, width: 0.4 })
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
    const layout = layoutDay([entry], 'Europe/Berlin', dayOfIso('2026-03-29'), room(40))
    expect(layout.blocks).toHaveLength(1)
    expect(layout.blocks[0]).toMatchObject({ startMinute: 90, endMinute: 210 })
  })

  test('an entry knows until when its text stays clear of later ones', () => {
    const at = (key: string, from: number, to: number) => item(key, localMs('2026-06-16', 0, from), localMs('2026-06-16', 0, to))
    const { blocks } = layoutDay([at('long', 540, 720), at('soon', 570, 600), at('later', 660, 690)], 'UTC', dayOfIso('2026-06-16'), room(40))
    expect(blocks.map(({ item, clearUntil }) => [item.key, clearUntil])).toEqual([['long', 570], ['soon', 600], ['later', 690]])
  })

  test('an event across midnight is split into two continuing blocks', () => {
    const day = dayOfIso('2026-12-15')
    const start = day * MS_DAY + 22 * MS_HOUR
    const entry = item('night', start, start + 4 * MS_HOUR)
    const first = layoutDay([entry], 'UTC', day, room(40)).blocks[0]
    const second = layoutDay([entry], 'UTC', day + 1, room(40)).blocks[0]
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
          const blocks = layoutDay(list, 'UTC', day, room(40)).blocks.map((b) => b.item.key)
          const expected = list.filter((o) => o.startDay <= day && o.endDay > day).map((o) => o.key)
          expect([...blocks].sort()).toEqual([...expected].sort())
        }
      }),
      { numRuns: 200 },
    )
  })
})
