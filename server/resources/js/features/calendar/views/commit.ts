import { makeEvent } from '../engine/build'
import type { CalendarEvent, EventPatch } from '../engine/model'
import type { Occurrence } from '../engine/occurrence'
import { formatDuration, formatLocal, formatLocalDate, MS_MINUTE, zoneTable } from '../engine/time'
import type { Interval } from '@/ui/schedule/machine'

export function intervalToPatch(occurrence: Occurrence, interval: Interval, displayZone: string): EventPatch {
  if (interval.allDay) {
    const firstDay = Math.floor(interval.start / 1440)
    const days = Math.max(1, Math.round((interval.end - interval.start) / 1440))
    return { start: `${formatLocalDate(firstDay)}T00:00:00`, duration: `P${days}D`, showWithoutTime: true, timeZone: null }
  }
  const display = zoneTable(displayZone)
  const startMs = display.localToInstant(interval.start * MS_MINUTE)
  const endMs = display.localToInstant(interval.end * MS_MINUTE)
  const zone = occurrence.allDay ? displayZone : occurrence.zone
  const local = zone ? zoneTable(zone).instantToLocal(startMs) : display.instantToLocal(startMs)
  return {
    start: formatLocal(local),
    duration: formatDuration({ days: 0, ms: Math.max(MS_MINUTE, endMs - startMs) }),
    showWithoutTime: false,
    timeZone: zone,
  }
}

export function occurrenceInterval(occurrence: Occurrence, displayZone: string): Interval {
  if (occurrence.allDay) return { start: occurrence.startDay * 1440, end: occurrence.endDay * 1440, allDay: true }
  const display = zoneTable(displayZone)
  return {
    start: Math.round(display.instantToLocal(occurrence.startMs) / MS_MINUTE),
    end: Math.max(Math.round(display.instantToLocal(occurrence.endMs) / MS_MINUTE), Math.round(display.instantToLocal(occurrence.startMs) / MS_MINUTE) + 1),
    allDay: false,
  }
}

export function newEventFromInterval(id: string, calendarId: string, title: string, interval: Interval, displayZone: string, extra: Partial<CalendarEvent> = {}): CalendarEvent {
  const base = makeEvent(id, { calendarId, title, timeZone: interval.allDay ? null : displayZone, ...extra })
  const probe: EventPatch = interval.allDay
    ? { start: `${formatLocalDate(Math.floor(interval.start / 1440))}T00:00:00`, duration: `P${Math.max(1, Math.round((interval.end - interval.start) / 1440))}D`, showWithoutTime: true, timeZone: null }
    : timedPatch(interval, displayZone)
  return { ...base, ...probe }
}

function timedPatch(interval: Interval, displayZone: string): EventPatch {
  const display = zoneTable(displayZone)
  const startMs = display.localToInstant(interval.start * MS_MINUTE)
  const endMs = display.localToInstant(interval.end * MS_MINUTE)
  return {
    start: formatLocal(display.instantToLocal(startMs)),
    duration: formatDuration({ days: 0, ms: Math.max(MS_MINUTE, endMs - startMs) }),
    showWithoutTime: false,
    timeZone: displayZone,
  }
}

export function cloneFromOccurrence(id: string, occurrence: Occurrence, interval: Interval, displayZone: string): CalendarEvent {
  const patch = intervalToPatch(occurrence, interval, displayZone)
  const { recurrenceRules: _rules, excludedRecurrenceRules: _excluded, recurrenceOverrides: _overrides, ...base } = occurrence.source
  return makeEvent(id, {
    ...base,
    id,
    uid: `${id}@a.cloud`,
    title: occurrence.title,
    location: occurrence.location,
    ...patch,
  })
}
