import { describe, expect, test } from 'vitest'
import { DEFAULT_SETTINGS, prefsOf } from '../state/prefs'
import { makeEvent } from '../engine/build'
import { expandEvent } from '../engine/expand'
import type { Participant } from '../engine/model'
import { entriesOf, scheduleView } from './schedule'

const t = (key: string) => key

function occurrence(fields: Parameters<typeof makeEvent>[1]) {
  const day = Date.parse('2026-06-17T00:00:00Z')
  const found = expandEvent(makeEvent('e', { start: '2026-06-17T10:00:00', duration: 'PT1H', timeZone: 'Europe/Berlin', ...fields }), day, day + 86_400_000, { displayZone: 'Europe/Berlin', myAddresses: ['me@example.org'] })[0]
  if (!found) throw new Error('no occurrence')
  return found
}

function entryOf(fields: Parameters<typeof makeEvent>[1], editable = true) {
  const entry = entriesOf([occurrence(fields)], new Map([['work', '#d50000']]), new Set(editable ? ['work'] : []), t)[0]
  if (!entry) throw new Error('no entry')
  return entry
}

describe('events as schedule entries', () => {
  test('a timed event becomes instants, an all-day event becomes days with an open end', () => {
    expect(entryOf({ title: 'Call' })).toMatchObject({ title: 'Call', start: '2026-06-17T08:00:00.000Z', end: '2026-06-17T09:00:00.000Z', allDay: false, state: 'firm', editable: true })
    expect(entryOf({ start: '2026-06-17T00:00:00', duration: 'P2D', showWithoutTime: true, timeZone: null })).toMatchObject({ start: '2026-06-17', end: '2026-06-19', allDay: true })
  })

  test('free and tentative events keep their own look and foreign calendars cannot be changed', () => {
    expect(entryOf({ freeBusyStatus: 'free' }).state).toBe('free')
    expect(entryOf({ status: 'tentative' }).state).toBe('tentative')
    expect(entryOf({}, false).editable).toBe(false)
  })

  test('an open invitation offers both answers', () => {
    const attendee: Participant = { email: 'me@example.org', name: 'Me', participationStatus: 'needs-action', roles: ['attendee'], kind: 'individual' }
    const entry = entryOf({ participants: { me: attendee } })
    expect(entry.state).toBe('tentative')
    expect(entry.actions?.map((action) => action.id)).toEqual(['accepted', 'declined'])
    expect(entryOf({}).actions).toBeUndefined()
  })
})

test('the views of the calendar map to the views of the schedule', () => {
  const prefs = prefsOf(DEFAULT_SETTINGS)
  expect(scheduleView('4days', 7, prefs)).toMatchObject({ view: 'day', dayCount: 4 })
  expect(scheduleView('workweek', 7, prefs)).toMatchObject({ view: 'week', weekStart: 1, hiddenWeekdays: [6, 7] })
  expect(scheduleView('week', 7, prefs)).toMatchObject({ view: 'week', weekStart: 7, hiddenWeekdays: [] })
  expect(scheduleView('week', 7, { ...prefs, showWeekends: false })).toMatchObject({ hiddenWeekdays: [6, 7] })
  expect(scheduleView('agenda', 1, prefs)).toEqual({ view: 'list' })
})
