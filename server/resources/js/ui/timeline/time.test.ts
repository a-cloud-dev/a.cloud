import { describe, expect, test } from 'vitest'
import { dayOf, isoOf, rangeFor, segments, shifted, weekday } from './time'
import { visibleRows } from './rows'

const day = dayOf

describe('the days of a timeline', () => {
  test('are numbers that turn back into the same day', () => {
    expect(isoOf(day('2026-03-02'))).toBe('2026-03-02')
    expect(weekday(day('2026-03-02'))).toBe(0)
    expect(weekday(day('2026-03-08'))).toBe(6)
  })

  test('are cut into weeks, months, quarters and years', () => {
    const cut = (unit: 'week' | 'month' | 'quarter' | 'year') => segments(unit, day('2026-02-25'), day('2026-04-03')).map(([from]) => isoOf(from))

    expect(cut('week')).toEqual(['2026-02-23', '2026-03-02', '2026-03-09', '2026-03-16', '2026-03-23', '2026-03-30'])
    expect(cut('month')).toEqual(['2026-02-01', '2026-03-01', '2026-04-01'])
    expect(cut('quarter')).toEqual(['2026-01-01', '2026-04-01'])
    expect(cut('year')).toEqual(['2026-01-01'])
  })

  test('the range holds every day and today, with room around, and fills the width', () => {
    const range = rangeFor([day('2026-03-02'), day('2026-05-01')], day('2026-03-10'), 'week', 100)

    expect(isoOf(range.from)).toBe('2026-02-16')
    expect(range.to).toBeGreaterThanOrEqual(day('2026-05-15'))
    expect(rangeFor([], day('2026-03-10'), 'quarter', 3000).to - rangeFor([], day('2026-03-10'), 'quarter', 3000).from).toBeGreaterThanOrEqual(1000)
    expect(rangeFor([day('0001-01-01')], day('2026-03-10'), 'month', 100).from).toBeGreaterThan(day('2015-01-01'))
  })

  test('moving keeps the length, an end never passes the other', () => {
    const bar = { start: 10, end: 14 }

    expect(shifted('move', bar, 3)).toEqual({ start: 13, end: 17 })
    expect(shifted('start', bar, 9)).toEqual({ start: 14, end: 14 })
    expect(shifted('end', bar, -9)).toEqual({ start: 10, end: 10 })
  })
})

describe('the rows of a timeline', () => {
  const rows = [
    { id: 'a', title: 'A' },
    { id: 'c', title: 'C', parent: 'b' },
    { id: 'b', title: 'B' },
    { id: 'd', title: 'D', parent: 'c' },
    { id: 'e', title: 'E', parent: 'gone' },
    { id: 'f', title: 'F', parent: 'g' },
    { id: 'g', title: 'G', parent: 'f' },
  ]
  const shown = (folded: string[]) => visibleRows(rows, (row) => folded.includes(row.id)).map((line) => `${'-'.repeat(line.depth)}${line.row.id}${line.parent ? '+' : ''}`)

  test('stand under their parents, and a lost or circling one is still shown', () => {
    expect(shown([])).toEqual(['a', 'b+', '-c+', '--d', 'e', 'f+', '-g+'])
  })

  test('a folded one hides everything under it', () => {
    expect(shown(['b'])).toEqual(['a', 'b+', 'e', 'f+', '-g+'])
  })
})
