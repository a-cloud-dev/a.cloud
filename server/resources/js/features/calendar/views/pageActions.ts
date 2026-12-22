import type { Dispatch } from 'react'
import { isMe } from '../engine/identity'
import type { CalendarEnv } from '../state/env'
import type { Guest } from '../state/editorDraft'
import type { CalendarMessageKey } from '../messages'
import type { ViewAction, ViewState } from '../state/viewState'
import type { ScheduleAnchor, ScheduleChange, ScheduleSpan } from '@/ui/ScheduleGrid'
import { intervalOfSpan } from '@/ui/schedule/items'
import type { Interval } from '@/ui/schedule/machine'
import { canEdit, type CalendarEvent, type Participant, type ParticipationStatus } from '../engine/model'
import type { Occurrence } from '../engine/occurrence'
import { deleteOccurrence, editOccurrence, type EntityChange, type Scope } from '../engine/series'
import type { QuickParse } from '../nlp/parse'
import { MS_MINUTE } from '../engine/time'
import { loadParser } from '../nlp/loader'
import { cloneFromOccurrence, intervalToPatch, newEventFromInterval } from './commit'

type Context = {
  env: CalendarEnv
  view: ViewState
  dispatch: Dispatch<ViewAction>
  occurrences: ReadonlyMap<string, Occurrence>
  parse: ((text: string) => QuickParse) | null
  nowLocal: number
}

let counter = 0

export function newId(): string {
  counter += 1
  return `n${Date.now().toString(36)}${counter}`
}

export function derivedInterval(quick: NonNullable<ViewState['quick']>, parsed: QuickParse | null): Interval {
  if (parsed?.startLocal != null) {
    const start = Math.round(parsed.startLocal / MS_MINUTE)
    const end = parsed.endLocal != null ? Math.round(parsed.endLocal / MS_MINUTE) : start + (parsed.allDay ? 1440 : 60)
    return { start, end: Math.max(end, start + (parsed.allDay ? 1440 : 15)), allDay: parsed.allDay }
  }
  return quick.interval
}

function labelKey(kind: string): CalendarMessageKey {
  if (kind === 'created') return 'cal.toast.created'
  if (kind === 'deleted') return 'cal.toast.deleted'
  if (kind === 'copied') return 'cal.toast.copied'
  if (kind === 'resized') return 'cal.toast.resized'
  if (kind === 'edited') return 'cal.toast.edited'
  return 'cal.toast.moved'
}

export function toastLabel(label: string, t: CalendarEnv['t']): string {
  return t(labelKey(label))
}

function writableCalendar(env: CalendarEnv): string {
  const calendars = env.store.getState().calendars
  return (calendars.find((calendar) => canEdit(calendar) && calendar.isVisible) ?? calendars.find((calendar) => canEdit(calendar)))?.id ?? ''
}

export function createActions(ctx: Context) {
  const { env, view, dispatch } = ctx
  const store = env.store
  const zone = env.displayZone

  const announce = (message: string) => dispatch({ type: 'announce', value: message })

  const commitEdit = (label: string, event: CalendarEvent, recurrenceId: string | null, patch: Parameters<typeof editOccurrence>[2], scope: Scope) => {
    store.commit(label, editOccurrence(event, recurrenceId, patch, scope, newId), { kind: 'update', event, recurrenceId, scope, patch })
  }

  const requestEdit = (label: string, occurrence: Occurrence, patch: Parameters<typeof editOccurrence>[2]) => {
    if (occurrence.source.recurrenceRules.length > 0 && occurrence.recurrenceId !== null) {
      dispatch({ type: 'scope', value: { label, eventId: occurrence.eventId, recurrenceId: occurrence.recurrenceId, patch, copy: false } })
      return
    }
    commitEdit(label, occurrence.source, occurrence.recurrenceId, patch, 'all')
  }

  const moveOrResize = (id: string, interval: Interval, copy: boolean, label: 'moved' | 'resized') => {
    const occurrence = ctx.occurrences.get(id)
    if (!occurrence) return
    if (copy) {
      const clone = cloneFromOccurrence(newId(), occurrence, interval, zone)
      store.commit('copied', [{ id: clone.id, before: null, after: clone }], { kind: 'create', event: clone })
      announce(env.t('cal.announce.created', { title: occurrence.title, when: env.fmt.dayLong(Math.floor(interval.start / 1440)) }))
      return
    }
    requestEdit(label, occurrence, intervalToPatch(occurrence, interval, zone))
    announce(env.t('cal.announce.moved', { title: occurrence.title, when: env.fmt.dayLong(Math.floor(interval.start / 1440)) }))
  }

  const openQuick = (interval: Interval, at: ScheduleAnchor, people: string[] = [], title = '', extra?: { description?: string; guests?: Guest[] }) => {
    loadParser()
    dispatch({
      type: 'quick',
      value: {
        x: at.x,
        y: at.y,
        side: at.side ?? 'right',
        interval,
        title,
        description: extra?.description ?? '',
        calendarId: writableCalendar(env),
        people,
        extraGuests: extra?.guests ?? [],
      },
    })
  }

  const open = (id: string, at: ScheduleAnchor) => {
    dispatch({ type: 'select', id })
    dispatch({ type: 'popover', value: { occurrenceId: id, x: at.x, y: at.y } })
  }

  const createAt = (span: ScheduleSpan, at: ScheduleAnchor) => openQuick(intervalOfSpan(span, zone), at)

  const change = (id: string, span: ScheduleSpan, { kind, copy }: ScheduleChange) => moveOrResize(id, intervalOfSpan(span, zone), copy, kind === 'move' ? 'moved' : 'resized')

  const saveQuick = () => {
    const quick = view.quick
    if (!quick) return
    const parsed = ctx.parse && quick.title ? ctx.parse(quick.title) : null
    const interval = derivedInterval(quick, parsed)
    const title = (parsed?.title || quick.title).trim()
    const lowered = parsed?.participants.map((name) => name.toLowerCase()) ?? []
    const matched = env.people.filter((person) => quick.people.includes(person.id) || lowered.includes(person.name.split(' ')[0]?.toLowerCase() ?? ''))
    const extraGuests = quick.extraGuests ?? []
    const participants: Record<string, Participant> = {}
    if (matched.length > 0 || extraGuests.length > 0) {
      const me = env.people.find((person) => isMe(env.myAddresses, person.email))
      if (me) participants[me.id] = { name: me.name, email: me.email, roles: ['owner'], participationStatus: 'accepted', kind: 'individual' }
      const seen = new Set<string>()
      for (const person of matched) {
        if (isMe(env.myAddresses, person.email)) continue
        seen.add(person.email.toLowerCase())
        participants[person.id] = { name: person.name, email: person.email, roles: ['attendee'], participationStatus: 'needs-action', kind: 'individual' }
      }
      for (const guest of extraGuests) {
        const lower = guest.email.toLowerCase()
        if (seen.has(lower) || isMe(env.myAddresses, guest.email)) continue
        seen.add(lower)
        participants[guest.id] = { name: guest.name, email: guest.email, roles: ['attendee'], participationStatus: 'needs-action', kind: 'individual' }
      }
    }
    const event = newEventFromInterval(newId(), quick.calendarId, title, interval, zone, {
      location: parsed?.location ?? '',
      description: quick.description ?? '',
      recurrenceRules: parsed?.recurrence ? [parsed.recurrence] : [],
      participants,
      alerts: env.prefs.defaultReminder === null ? [] : [{ minutesBefore: env.prefs.defaultReminder }],
    })
    store.commit('created', [{ id: event.id, before: null, after: event }], { kind: 'create', event })
    dispatch({ type: 'closeAll' })
    announce(env.t('cal.announce.created', { title: title || env.t('cal.noTitle'), when: env.fmt.dayLong(Math.floor(interval.start / 1440)) }))
  }

  const remove = (occurrence: Occurrence, scope: Scope) => {
    const changes: EntityChange[] = deleteOccurrence(occurrence.source, occurrence.recurrenceId, scope)
    store.commit('deleted', changes, { kind: 'delete', event: occurrence.source, recurrenceId: occurrence.recurrenceId, scope })
    announce(env.t('cal.announce.deleted', { title: occurrence.title }))
  }

  const requestDelete = (occurrence: Occurrence) => {
    if (occurrence.source.recurrenceRules.length > 0 && occurrence.recurrenceId !== null) {
      dispatch({ type: 'deleting', value: { eventId: occurrence.eventId, recurrenceId: occurrence.recurrenceId } })
      return
    }
    remove(occurrence, 'all')
    dispatch({ type: 'popover', value: null })
  }

  const rsvp = (occurrence: Occurrence, status: ParticipationStatus) => {
    const participants = Object.fromEntries(
      Object.entries(occurrence.source.participants).map(([key, participant]) => [key, isMe(env.myAddresses, participant.email) ? { ...participant, participationStatus: status } : participant]),
    )
    store.commit('edited', editOccurrence(occurrence.source, occurrence.recurrenceId, { participants }, 'all', newId), { kind: 'rsvp', event: occurrence.source, status })
  }

  return { open, createAt, change, saveQuick, remove, requestDelete, rsvp, openQuick, commitEdit, requestEdit, announce }
}
