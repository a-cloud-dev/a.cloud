import { describe, expect, test } from 'vitest'
import { messageOf } from '../fixtures'
import { GROUP_GAP_MS, dayDistance, timelineRows, toMillis } from './group'

const START = new Date(2026, 11, 16, 9, 0, 0).getTime()

const shape = (rows: ReturnType<typeof timelineRows>) => rows.map((row) => (row.kind === 'day' ? 'day' : row.first ? 'first' : 'next'))

describe('timelineRows', () => {
  test('consecutive messages of one sender within five minutes form one group', () => {
    expect(shape(timelineRows([messageOf({ at: START }), messageOf({ at: START + 60_000 }), messageOf({ at: START + 2 * 60_000 })], null))).toEqual(['day', 'first', 'next', 'next'])
  })

  test('another sender or a long pause starts a new group', () => {
    const rows = timelineRows([messageOf({ at: START }), messageOf({ at: START + 1000, sender: '@bob:example.test' }), messageOf({ at: START + 1000 + GROUP_GAP_MS + 1, sender: '@bob:example.test' })], null)
    expect(shape(rows)).toEqual(['day', 'first', 'first', 'first'])
  })

  test('a new day inserts one day separator before its first message', () => {
    const next = new Date(2026, 11, 17, 9, 0, 0).getTime()
    expect(shape(timelineRows([messageOf({ at: START }), messageOf({ at: next })], null))).toEqual(['day', 'first', 'day', 'first'])
  })

  test('the first unread message starts a group', () => {
    const unread = messageOf({ at: START + 1000 })
    expect(shape(timelineRows([messageOf({ at: START }), unread], unread.id))).toEqual(['day', 'first', 'first'])
  })
})

describe('time helpers', () => {
  test('seconds are widened to milliseconds and milliseconds are kept', () => {
    expect(toMillis(1_700_000_000)).toBe(1_700_000_000_000)
    expect(toMillis(1_700_000_000_000)).toBe(1_700_000_000_000)
  })

  test('day distance counts calendar days, not 24 hour spans', () => {
    const lateEvening = new Date(2026, 11, 15, 23, 50).getTime()
    const earlyMorning = new Date(2026, 11, 16, 0, 10).getTime()
    expect(dayDistance(lateEvening, earlyMorning)).toBe(1)
    expect(dayDistance(earlyMorning, earlyMorning)).toBe(0)
  })
})
