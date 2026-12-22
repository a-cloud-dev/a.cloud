import { describe, expect, test } from 'vitest'
import { fill } from '../fill'
import { intervalOfSpan, spanOfInterval } from './items'
import { nudged } from './itemKeys'
import { dayOfIso } from './time'

const ZONE = 'Europe/Berlin'
const DAY = 1440

describe('spans', () => {
  test('a timed span survives the way through the grid, also on days with a clock change', () => {
    for (const [start, end] of [
      ['2026-06-17T08:00:00.000Z', '2026-06-17T09:15:00.000Z'],
      ['2026-03-29T00:30:00.000Z', '2026-03-29T01:30:00.000Z'],
      ['2026-12-31T22:00:00.000Z', '2027-01-01T03:00:00.000Z'],
    ] as const) {
      expect(spanOfInterval(intervalOfSpan({ start, end, allDay: false }, ZONE), ZONE)).toEqual({ start, end, allDay: false })
    }
  })

  test('an all-day span ends on the day after its last day', () => {
    const span = { start: '2026-06-17', end: '2026-06-19', allDay: true }
    const interval = intervalOfSpan(span, ZONE)
    expect(interval).toEqual({ start: dayOfIso('2026-06-17') * DAY, end: dayOfIso('2026-06-19') * DAY, allDay: true })
    expect(spanOfInterval(interval, ZONE)).toEqual(span)
  })
})

describe('moving with the keyboard', () => {
  const timed = { start: 600, end: 660, allDay: false }

  test('up and down go by a quarter of an hour, left and right by a day', () => {
    expect(nudged(timed, 'ArrowDown', false)).toMatchObject({ start: 615, end: 675 })
    expect(nudged(timed, 'ArrowUp', false)).toMatchObject({ start: 585, end: 645 })
    expect(nudged(timed, 'ArrowRight', false)).toMatchObject({ start: 600 + DAY, end: 660 + DAY })
  })

  test('changing the length never goes below the smallest one', () => {
    expect(nudged(timed, 'ArrowDown', true)).toMatchObject({ start: 600, end: 675 })
    expect(nudged({ ...timed, end: 615 }, 'ArrowUp', true)).toMatchObject({ start: 600, end: 615 })
  })

  test('an all-day entry moves and grows by whole days', () => {
    const allDay = { start: DAY, end: 2 * DAY, allDay: true }
    expect(nudged(allDay, 'ArrowDown', false)).toMatchObject({ start: 2 * DAY, end: 3 * DAY })
    expect(nudged(allDay, 'ArrowUp', true)).toMatchObject({ start: DAY, end: 2 * DAY })
  })
})

test('texts with gaps are filled by name and keep unknown gaps', () => {
  expect(fill('{day}, {count} entries', { day: 'Monday', count: 3 })).toBe('Monday, 3 entries')
  expect(fill('{other}', { day: 'Monday' })).toBe('{other}')
})
