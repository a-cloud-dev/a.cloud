import type { Interval } from './machine'
import { dayNumberOf, dayOfIso, formatLocalDate, MS_DAY, MS_MINUTE, zoneTable } from './time'
import type { useT } from '@/i18n'
import type { ScheduleEntry, ScheduleSpan } from './types'

export type Item = {
  key: string
  entry: ScheduleEntry
  allDay: boolean
  startMs: number
  endMs: number
  startDay: number
  endDay: number
  isPast: boolean
}

const MINUTES_PER_DAY = 1440

export function itemOf(entry: ScheduleEntry, zone: string, now: number): Item | null {
  const table = zoneTable(zone)
  if (entry.allDay) {
    const startDay = dayOfIso(entry.start)
    const endDay = Math.max(startDay + 1, dayOfIso(entry.end))
    if (!Number.isFinite(endDay)) return null
    const endMs = table.localToInstant(endDay * MS_DAY)
    return { key: entry.key, entry, allDay: true, startMs: table.localToInstant(startDay * MS_DAY), endMs, startDay, endDay, isPast: endMs <= now }
  }
  const startMs = Date.parse(entry.start)
  const endMs = Math.max(startMs, Date.parse(entry.end))
  if (!Number.isFinite(endMs)) return null
  const startDay = dayNumberOf(table.instantToLocal(startMs))
  const endDay = Math.max(startDay + 1, dayNumberOf(table.instantToLocal(Math.max(startMs, endMs - 1))) + 1)
  return { key: entry.key, entry, allDay: false, startMs, endMs, startDay, endDay, isPast: endMs <= now }
}

export function itemsOf(entries: readonly ScheduleEntry[], zone: string, now: number): Item[] {
  return entries.map((entry) => itemOf(entry, zone, now)).filter((item): item is Item => item !== null)
}

export function isBar(item: Item): boolean {
  return item.allDay || item.endMs - item.startMs >= MS_DAY
}

export function compareItems(a: Item, b: Item): number {
  if (a.allDay !== b.allDay) return a.allDay ? -1 : 1
  if (a.startMs !== b.startMs) return a.startMs - b.startMs
  const lengthA = a.endMs - a.startMs
  const lengthB = b.endMs - b.startMs
  if (lengthA !== lengthB) return lengthB - lengthA
  return a.key < b.key ? -1 : a.key > b.key ? 1 : 0
}

export function byStart(a: Item, b: Item): number {
  return a.startMs - b.startMs || (a.key < b.key ? -1 : a.key > b.key ? 1 : 0)
}

function spokenState({ state, declined }: Pick<ScheduleEntry, 'state' | 'declined'>, t: ReturnType<typeof useT>): string {
  if (declined) return t('plugin.calendar.state.declined')
  return state === 'unanswered' || state === 'tentative' ? t(`plugin.calendar.state.${state}`) : ''
}

export function spokenTitle(entry: ScheduleEntry, t: ReturnType<typeof useT>): string {
  const { title, check } = entry
  const name = [title || t('plugin.calendar.untitled'), spokenState(entry, t)].filter(Boolean).join(', ')
  if (check === undefined) return name
  return t(check === 'done' ? 'plugin.calendar.doneTask' : 'plugin.calendar.task', { title: name })
}

export function sameEntry(a: ScheduleEntry, b: ScheduleEntry): boolean {
  return (
    a === b ||
    (a.key === b.key && a.title === b.title && a.icon === b.icon && a.start === b.start && a.end === b.end && a.allDay === b.allDay && a.color === b.color && a.state === b.state && a.editable === b.editable && a.declined === b.declined && a.check === b.check && String(a.also) === String(b.also) && String(a.lanes) === String(b.lanes) && a.detail === b.detail && a.bufferMinutes === b.bufferMinutes)
  )
}

export function intervalOfSpan(span: ScheduleSpan, zone: string): Interval {
  if (span.allDay) {
    const first = dayOfIso(span.start)
    return { start: first * MINUTES_PER_DAY, end: Math.max(first + 1, dayOfIso(span.end)) * MINUTES_PER_DAY, allDay: true }
  }
  const table = zoneTable(zone)
  const start = Math.round(table.instantToLocal(Date.parse(span.start)) / MS_MINUTE)
  return { start, end: Math.max(Math.round(table.instantToLocal(Date.parse(span.end)) / MS_MINUTE), start + 1), allDay: false }
}

export function spanOfInterval(interval: Interval, zone: string): ScheduleSpan {
  if (interval.allDay) {
    const first = Math.floor(interval.start / MINUTES_PER_DAY)
    return { start: formatLocalDate(first), end: formatLocalDate(first + Math.max(1, Math.round((interval.end - interval.start) / MINUTES_PER_DAY))), allDay: true }
  }
  const table = zoneTable(zone)
  const start = table.localToInstant(interval.start * MS_MINUTE)
  const end = table.localToInstant(interval.end * MS_MINUTE)
  return { start: new Date(start).toISOString(), end: new Date(Math.max(end, start + MS_MINUTE)).toISOString(), allDay: false }
}
