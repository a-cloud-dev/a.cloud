import { isMe } from '../engine/identity'
import type { EventKind, FreeBusyStatus, Participant, Privacy, RecurrenceRule } from '../engine/model'
import type { Occurrence } from '../engine/occurrence'
import { formatLocalDate, MS_MINUTE, parseLocal } from '../engine/time'
import type { Interval } from '@/ui/schedule/machine'

export type RepeatChoice = 'none' | 'daily' | 'weekdays' | 'weekly' | 'biweekly' | 'monthly' | 'yearly'

export type Guest = { id: string; name: string; email: string }

export type EditorDraft = {
  occurrenceId: string | null
  title: string
  calendarId: string
  allDay: boolean
  startDate: string
  startTime: string
  endDate: string
  endTime: string
  repeat: RepeatChoice
  recurrenceRule?: RecurrenceRule
  location: string
  description: string
  busy: FreeBusyStatus
  kind: EventKind
  guests: Guest[]
  alerts: number[]
  color: string | null
  privacy: Privacy
}

function pad(value: number): string {
  return String(value).padStart(2, '0')
}

function clock(minuteOfDay: number): string {
  return `${pad(Math.floor(minuteOfDay / 60))}:${pad(minuteOfDay % 60)}`
}

export function draftFromInterval(interval: Interval, calendarId: string, title: string, guests: Guest[] = []): EditorDraft {
  const startDay = Math.floor(interval.start / 1440)
  const endMinute = interval.allDay ? interval.end - 1440 : interval.end
  const endDay = Math.floor(endMinute / 1440)
  return {
    occurrenceId: null,
    title,
    calendarId,
    allDay: interval.allDay,
    startDate: formatLocalDate(startDay),
    startTime: clock(interval.start - startDay * 1440),
    endDate: formatLocalDate(endDay),
    endTime: clock(endMinute - endDay * 1440),
    repeat: 'none',
    location: '',
    description: '',
    busy: 'busy',
    kind: 'event',
    guests,
    alerts: [],
    color: null,
    privacy: 'public',
  }
}

export function draftFromOccurrence(occurrence: Occurrence, interval: Interval): EditorDraft {
  const invited = Object.entries(occurrence.source.participants)
    .filter(([, participant]) => !participant.roles.includes('owner'))
    .map(([id, participant]): Guest => ({ id, name: participant.name, email: participant.email }))
  const base = draftFromInterval(interval, occurrence.calendarId, occurrence.title, invited)
  return {
    ...base,
    occurrenceId: occurrence.id,
    location: occurrence.location,
    description: occurrence.source.description,
    busy: occurrence.busy ? 'busy' : 'free',
    kind: occurrence.kind,
    alerts: occurrence.source.alerts.map((alert) => alert.minutesBefore),
    color: occurrence.source.color,
    privacy: occurrence.source.privacy,
    repeat: occurrence.recurring ? 'weekly' : 'none',
  }
}

export function intervalFromDraft(draft: EditorDraft): Interval {
  const startDay = parseLocal(`${draft.startDate}T00:00:00`) / (MS_MINUTE * 1440)
  const endDay = parseLocal(`${draft.endDate}T00:00:00`) / (MS_MINUTE * 1440)
  if (draft.allDay) return { start: startDay * 1440, end: (Math.max(endDay, startDay) + 1) * 1440, allDay: true }
  const [sh = 0, sm = 0] = draft.startTime.split(':').map(Number)
  const [eh = 0, em = 0] = draft.endTime.split(':').map(Number)
  const start = startDay * 1440 + sh * 60 + sm
  const end = endDay * 1440 + eh * 60 + em
  return { start, end: Math.max(end, start + 15), allDay: false }
}

export function choiceForRule(rule: RecurrenceRule): RepeatChoice {
  if (rule.frequency === 'weekly') {
    if (rule.byDay?.length === 5) return 'weekdays'
    return rule.interval === 2 ? 'biweekly' : 'weekly'
  }
  return rule.frequency === 'daily' ? 'daily' : rule.frequency === 'monthly' ? 'monthly' : 'yearly'
}

export function rulesFor(choice: RepeatChoice): RecurrenceRule[] {
  switch (choice) {
    case 'none':
      return []
    case 'daily':
      return [{ frequency: 'daily' }]
    case 'weekdays':
      return [{ frequency: 'weekly', byDay: [{ day: 'mo' }, { day: 'tu' }, { day: 'we' }, { day: 'th' }, { day: 'fr' }] }]
    case 'weekly':
      return [{ frequency: 'weekly' }]
    case 'biweekly':
      return [{ frequency: 'weekly', interval: 2 }]
    case 'monthly':
      return [{ frequency: 'monthly' }]
    case 'yearly':
      return [{ frequency: 'yearly' }]
  }
}

export function participantsFor(guests: readonly Guest[], previous: Record<string, Participant>, myAddresses: readonly string[], myEmail: string, myName: string): Record<string, Participant> {
  if (guests.length === 0 && Object.keys(previous).length <= 1) return {}
  const found = (email: string) => Object.entries(previous).find(([, participant]) => participant.email.toLowerCase() === email.toLowerCase())
  const result: Record<string, Participant> = {}
  const mine = Object.entries(previous).find(([, participant]) => isMe(myAddresses, participant.email))
  result[mine?.[0] ?? 'me'] = mine?.[1] ?? { name: myName, email: myEmail, roles: ['owner'], participationStatus: 'accepted', kind: 'individual' }
  for (const guest of guests) {
    const existing = found(guest.email)
    result[existing?.[0] ?? guest.id] = existing?.[1] ?? { name: guest.name, email: guest.email, roles: ['attendee'], participationStatus: 'needs-action', kind: 'individual' }
  }
  return result
}
