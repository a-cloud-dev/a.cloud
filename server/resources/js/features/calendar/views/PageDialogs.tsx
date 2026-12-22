import { usePage } from '@inertiajs/react'
import type { Dispatch } from 'react'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { useNotice } from '@/ui/hooks/useNotice'
import { useEnv } from '../state/env'
import { calendarLabel } from '../ui/calendarNames'
import { DEFAULT_COLOR } from '../ui/palette'
import { choiceForRule, draftFromInterval, draftFromOccurrence, intervalFromDraft, participantsFor, rulesFor } from '../state/editorDraft'
import type { ViewAction, ViewState } from '../state/viewState'
import type { Person } from '../engine/model'
import type { Occurrence } from '../engine/occurrence'
import { editOccurrence } from '../engine/series'
import type { QuickParse } from '../nlp/parse'
import type { Interval } from '@/ui/schedule/machine'
import { EventEditor } from '../ui/EventEditor'
import { EventPopover } from '../ui/EventPopover'
import { QuickCreate } from '../ui/QuickCreate'
import { ScopeDialog } from '../ui/ScopeDialog'
import { ShortcutsDialog } from '../ui/ShortcutsDialog'
import { intervalToPatch, newEventFromInterval, occurrenceInterval } from './commit'
import { newId, toastLabel, type createActions } from './pageActions'
import type { CalendarModel } from './useCalendarModel'

type Props = {
  view: ViewState
  dispatch: Dispatch<ViewAction>
  model: CalendarModel
  actions: ReturnType<typeof createActions>
  people: readonly Person[]
  displayZone: string
  myEmail: string
  myAddresses: readonly string[]
  parsedQuick: QuickParse | null
  quickInterval: Interval | null
  editing: Occurrence | undefined
  popover: Occurrence | null
}

export function PageDialogs({ view, dispatch, model, actions, people, displayZone, myEmail, myAddresses, parsedQuick, quickInterval, editing, popover }: Props) {
  const { store, t } = useEnv()
  const calendar = model.state.calendars.find((candidate) => candidate.id === popover?.calendarId)
  const action = model.state.lastAction
  const toastOpen = action !== null && view.dismissedAction !== action
  useNotice(toastOpen ? action : null, (done) => {
    const what = toastLabel(done.label, t)
    notify(done.kind === 'commit' ? what : t(done.kind === 'undo' ? 'cal.toast.undone' : 'cal.toast.redone', { what }), { action: { label: done.kind === 'undo' ? t('cal.redo') : t('cal.undo'), run: () => (done.kind === 'undo' ? store.redo() : store.undo()) } })
    dispatch({ type: 'dismiss', value: done })
  })
  useNotice(model.state.failure, (failure) => {
    notifyError(t(failure === 'stale' ? 'cal.toast.stale' : 'cal.toast.failed'))
    store.clearFailure()
  })

  const commitScope = (scope: 'this' | 'following' | 'all') => {
    const pending = view.scope
    if (!pending) return
    const event = store.getState().events.get(pending.eventId)
    if (event) actions.commitEdit(pending.label, event, pending.recurrenceId, pending.patch, scope)
    dispatch({ type: 'scope', value: null })
  }
  const deleteScope = (scope: 'this' | 'following' | 'all') => {
    const target = view.deleting
    if (!target) return
    const occurrence = model.occurrenceMap.get(`${target.eventId}#${target.recurrenceId}`)
    if (occurrence) actions.remove(occurrence, scope)
    dispatch({ type: 'deleting', value: null })
  }
  const myName = usePage().props.me?.displayName ?? myEmail
  const saveEditor = () => {
    const draft = view.editor
    if (!draft) return
    const interval = intervalFromDraft(draft)
    const participants = participantsFor(draft.guests, editing?.source.participants ?? {}, myAddresses, myEmail, myName)
    const rules = draft.recurrenceRule ? [draft.recurrenceRule] : rulesFor(draft.repeat)
    const common = { title: draft.title, location: draft.location, description: draft.description, freeBusyStatus: draft.busy, kind: draft.kind, participants, alerts: draft.alerts.map((minutesBefore) => ({ minutesBefore })), color: draft.color, privacy: draft.privacy }
    if (editing) {
      const patch = { ...intervalToPatch(editing, interval, displayZone), ...common }
      if (editing.recurring || draft.repeat === 'none') actions.requestEdit('edited', editing, patch)
      else {
        store.commit('edited', editOccurrence(editing.source, null, patch, 'all', newId).map((change) => (change.after ? { ...change, after: { ...change.after, recurrenceRules: rules } } : change)), { kind: 'update', event: editing.source, recurrenceId: null, scope: 'all', patch, recurrenceRules: rules })
      }
    } else {
      const event = newEventFromInterval(newId(), draft.calendarId, draft.title, interval, displayZone, { ...common, recurrenceRules: rules })
      store.commit('created', [{ id: event.id, before: null, after: event }], { kind: 'create', event })
    }
    dispatch({ type: 'editor', value: null })
  }

  return (
    <>
      <EventPopover
        occurrence={popover}
        anchor={view.popover}
        calendarName={calendar ? calendarLabel(calendar, t) : ''}
        calendarColor={calendar?.color ?? DEFAULT_COLOR}
        canEdit={popover ? model.editableCalendars.has(popover.calendarId) : false}
        onClose={() => dispatch({ type: 'popover', value: null })}
        onEdit={() => popover && dispatch({ type: 'editor', value: draftFromOccurrence(popover, occurrenceInterval(popover, displayZone)) })}
        onDelete={() => popover && actions.requestDelete(popover)}
        onRsvp={(status) => popover && actions.rsvp(popover, status)}
      />
      {view.quick && quickInterval ? (
        <QuickCreate
          quick={view.quick}
          calendars={model.state.calendars}
          parsed={parsedQuick}
          summary={quickInterval}
          onTitle={(next) => view.quick && dispatch({ type: 'quick', value: { ...view.quick, title: next } })}
          onCalendar={(id) => view.quick && dispatch({ type: 'quick', value: { ...view.quick, calendarId: id } })}
          onSave={actions.saveQuick}
          onMore={() => {
            const quick = view.quick
            if (!quick) return
            const names = parsedQuick?.participants.map((name) => name.toLowerCase()) ?? []
            const matched = people.filter((person) => quick.people.includes(person.id) || names.includes(person.name.split(' ')[0]?.toLowerCase() ?? ''))
            const seen = new Set(matched.map((person) => person.email.toLowerCase()))
            const extras = (quick.extraGuests ?? []).filter((guest) => !seen.has(guest.email.toLowerCase()))
            const draft = draftFromInterval(quickInterval, quick.calendarId, parsedQuick?.title || quick.title, [...matched, ...extras])
            const rule = parsedQuick?.recurrence
            dispatch({ type: 'editor', value: { ...draft, location: parsedQuick?.location ?? '', description: quick.description ?? '', ...(rule ? { repeat: choiceForRule(rule), recurrenceRule: rule } : {}) } })
          }}
          onClose={() => dispatch({ type: 'quick', value: null })}
        />
      ) : null}
      {view.editor ? (
        <EventEditor
          draft={view.editor}
          calendars={model.state.calendars}
          editing={editing !== undefined}
          repeatLocked={editing?.recurring ?? false}
          onChange={(draft) => dispatch({ type: 'editor', value: draft })}
          onSave={saveEditor}
          onClose={() => dispatch({ type: 'editor', value: null })}
        />
      ) : null}
      <ScopeDialog key={view.scope ? 'edit' : 'x'} open={view.scope !== null} heading={t('cal.scope.title')} onChoose={commitScope} onCancel={() => dispatch({ type: 'scope', value: null })} />
      <ScopeDialog key={view.deleting ? 'del' : 'y'} open={view.deleting !== null} heading={t('cal.delete')} onChoose={deleteScope} onCancel={() => dispatch({ type: 'deleting', value: null })} />
      <ShortcutsDialog open={view.shortcuts} onClose={() => dispatch({ type: 'shortcuts', value: false })} />
    </>
  )
}
