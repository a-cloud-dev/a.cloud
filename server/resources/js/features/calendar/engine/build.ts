import { EVENT_DEFAULTS, type CalendarEvent, type EventFields } from './model'

export function makeEvent(id: string, fields: Partial<EventFields> & Partial<Omit<CalendarEvent, keyof EventFields>>): CalendarEvent {
  return {
    ...EVENT_DEFAULTS,
    id,
    uid: `${id}@a.cloud`,
    calendarId: 'work',
    recurrenceRules: [],
    excludedRecurrenceRules: [],
    recurrenceOverrides: {},
    sequence: 0,
    updated: '2026-01-01T00:00:00',
    ...fields,
  }
}
