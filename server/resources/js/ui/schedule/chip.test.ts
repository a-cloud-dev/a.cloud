import { expect, test } from 'vitest'
import { lookOf } from './chip'
import { itemsOf } from './items'
import type { ScheduleEntry } from './types'

const NOON = Date.parse('2026-06-17T12:00:00Z')
const base: ScheduleEntry = { key: 'a', title: 'Dentist', start: '2026-06-17T11:00:00Z', end: '2026-06-17T13:00:00Z', allDay: false, color: 'blue', state: 'firm', editable: true }

function look(change: Partial<ScheduleEntry> = {}): string {
  const [item] = itemsOf([{ ...base, ...change }], 'UTC', NOON)
  if (!item) throw new Error('no item')
  return lookOf(item)
}

test('a firm entry is filled until it is over, then it is weaker', () => {
  expect(look()).toContain('text-white')
  expect(look({ end: '2026-06-17T12:00:00Z' })).toContain('var(--background)_70%')
})

test('an all-day entry of today is not over', () => {
  expect(look({ allDay: true, start: '2026-06-17', end: '2026-06-18' })).toContain('text-white')
  expect(look({ allDay: true, start: '2026-06-16', end: '2026-06-17' })).toContain('var(--background)_70%')
})

test('an open invitation is an outline, a declined one is also struck', () => {
  expect(look({ state: 'unanswered' })).toContain('border-signal-blue')
  expect(look({ state: 'unanswered' })).not.toContain('line-through')
  expect(look({ declined: true })).toContain('border-signal-blue')
  expect(look({ declined: true })).toContain('line-through')
})
