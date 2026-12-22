import { useReducer, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { router, usePage } from '@inertiajs/react'
import { useLocale, useT } from '@/i18n'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { useIntent } from '@/features/connect/light'
import { useAppPrimary, useAppSettings } from '@/ui/hooks/appBar'
import { NAV_SLOT, closeNav, useSlot } from '@/ui/hooks/slot'
import { useContributeNewEntries } from '@/ui/hooks/newEntries'
import { useLoadOnChange } from '@/ui/hooks/useLoadOnChange'
import { useMinuteClock } from '@/ui/hooks/useMinuteClock'
import { calendarTranslator } from '../messages'
import { CalendarEnvContext, type CalendarEnv, type ContextSlots } from '../state/env'
import type { Guest } from '../state/editorDraft'
import { initialViewState, reduceView } from '../state/viewState'
import { stepAnchor, isGridView, type ViewKind } from '../state/range'
import type { CalendarStore } from '../state/store'
import type { CalendarSettings } from '@/types/api'
import type { CalendarPrefs } from '../state/prefs'
import { BIRTHDAYS_ID, rememberBirthdays } from '../data/birthdays'
import { useDeepLink } from './useDeepLink'
import { useReminders } from './useReminders'
import type { BusyInterval, Person } from '../engine/model'
import { dayOfIso, formatLocalDate, MS_DAY, MS_MINUTE, ymdOfDay, zoneTable } from '../engine/time'
import { loadParser, useParser } from '../nlp/loader'
import { ScheduleGrid } from '@/ui/ScheduleGrid'
import { makeFormatter } from '@/ui/schedule/format'
import { spanOfInterval } from '@/ui/schedule/items'
import { DEFAULT_COLOR, signalFor } from '../ui/palette'
import { Sidebar } from '../ui/Sidebar'
import { Header } from '../ui/Header'
import { createActions, derivedInterval } from './pageActions'
import { scheduleLabels, scheduleView } from './schedule'
import { useCalendarModel } from './useCalendarModel'
import { usePageKeys } from './usePageKeys'
import { FindTimePanel, PageDialogs, SettingsDialog, YearView } from './lazy'
import { CalendarPlusIcon } from 'lucide-react'

const FIND_WINDOW_MS = 14 * MS_DAY

export type CalendarPageProps = {
  store: CalendarStore
  displayZone: string
  myEmail: string
  myAddresses: readonly string[]
  people: readonly Person[]
  busy: ReadonlyMap<string, readonly BusyInterval[]>
  slots: ContextSlots
  weekStart: number
  isSample: boolean
  onSearchPeople?: (query: string) => void
  onBusy?: (ids: string[], fromMs: number, toMs: number) => void
  onRange?: (range: { fromMs: number; toMs: number }) => void
  zones: readonly string[]
  initialView?: ViewKind
  initialDay?: number
  settings: CalendarSettings
  prefs: CalendarPrefs
  reloadKey: number
  onReload: () => void
}

export function CalendarPage(props: CalendarPageProps) {
  const locale = useLocale()
  const phone = useIsPhone()
  const navSlot = useSlot(NAV_SLOT)
  const now = useMinuteClock()
  const t = calendarTranslator(locale)
  const fmt = makeFormatter(locale, props.displayZone)
  const env: CalendarEnv = { store: props.store, displayZone: props.displayZone, myEmail: props.myEmail, myAddresses: props.myAddresses, people: props.people, busy: props.busy, slots: props.slots, weekStart: props.weekStart, locale, t, fmt, now, isSample: props.isSample, prefs: props.prefs, reloadEvents: props.onReload }
  const todayNow = Math.floor(zoneTable(props.displayZone).instantToLocal(now) / MS_DAY)
  const [view, dispatch] = useReducer(reduceView, undefined, () => initialViewState(props.initialDay ?? todayNow, props.initialView ?? (phone ? 'day' : 'week'), props.settings.secondZone))
  const model = useCalendarModel(env, view)
  const table = zoneTable(props.displayZone)
  useLoadOnChange(`${model.range.fromDay}:${model.range.toDay}:${props.displayZone}:${props.reloadKey}`, () =>
    props.onRange?.({ fromMs: table.localToInstant((model.range.fromDay - 7) * MS_DAY), toMs: table.localToInstant((model.range.toDay + 7) * MS_DAY) }),
  )
  useLoadOnChange(`${view.findTime.open}:${view.findTime.people.join(',')}`, () => {
    if (view.findTime.open) props.onBusy?.(view.findTime.people, Math.floor(now / MS_DAY) * MS_DAY, Math.floor(now / MS_DAY) * MS_DAY + FIND_WINDOW_MS + MS_DAY)
  })
  const parser = useParser()
  const [settingsOpen, setSettingsOpen] = useState(false)
  useReminders(env)
  const mainRef = useRef<HTMLDivElement>(null)
  const centre = () => {
    const rect = mainRef.current?.getBoundingClientRect()
    return { x: (rect?.left ?? 0) + Math.max(16, (rect?.width ?? 600) / 2 - 224), y: (rect?.top ?? 0) + 120 }
  }
  const nowLocal = zoneTable(props.displayZone).instantToLocal(now)
  const actions = createActions({
    env,
    view,
    dispatch,
    occurrences: model.occurrenceMap,
    parse: parser ? (text) => parser.parseQuick(text, nowLocal, locale) : null,
    nowLocal,
  })
  const store = props.store
  const undoable = model.state.undoStack.length > 0
  usePageKeys({ env, view, dispatch, model, actions, centre })

  const popover = view.popover ? model.occurrenceMap.get(view.popover.occurrenceId) ?? null : null
  const parsedQuick = view.quick && parser && view.quick.title ? parser.parseQuick(view.quick.title, nowLocal, locale) : null
  const quickInterval = view.quick ? derivedInterval(view.quick, parsedQuick) : null
  const quickColor = signalFor(model.colors.get(view.quick?.calendarId ?? '') ?? DEFAULT_COLOR)
  const editing = view.editor?.occurrenceId ? model.occurrenceMap.get(view.editor.occurrenceId) : undefined
  const title = view.view === 'year' ? String(ymdOfDay(view.anchorDay).year) : phone ? fmt.monthShort(view.anchorDay) : view.view === 'day' ? fmt.dayLong(view.anchorDay) : view.view === 'month' ? fmt.monthYear(view.anchorDay) : fmt.rangeTitle(model.range.fromDay, model.range.toDay - 1)
  const openCreate = (title = '', guestEmails: readonly string[] = [], extra?: { description?: string; guests?: Guest[] }) => {
    loadParser()
    const start = Math.ceil((env.now + MS_MINUTE) / (30 * MS_MINUTE)) * 30 * MS_MINUTE
    const local = Math.round(zoneTable(props.displayZone).instantToLocal(start) / MS_MINUTE)
    const day = model.days.includes(model.today) || !isGridView(view.view) ? model.today : (model.days[0] ?? model.today)
    const minute = model.days.includes(model.today) ? local : day * 1440 + 9 * 60
    const matched = props.people.filter((person) => guestEmails.includes(person.email.toLowerCase())).map((person) => person.id)
    actions.openQuick({ start: minute, end: minute + 60, allDay: false }, centre(), matched, title, extra)
  }
  const pageUrl = usePage().url
  useDeepLink({ url: pageUrl, occurrences: model.occurrences, rangeKey: `${model.range.fromDay}`, dispatch, centre })
  const createRequested = new URL(pageUrl, 'http://local').searchParams.get('new') === '1'
  useLoadOnChange(createRequested ? 'new' : 'idle', () => {
    if (!createRequested) return
    openCreate()
    router.replace({ url: '/calendar', preserveState: true })
  })
  const core = useT()
  useAppPrimary({ label: core('shell.new.event'), icon: CalendarPlusIcon, run: () => openCreate() })
  useAppSettings(() => setSettingsOpen(true))
  useIntent('calendar', (intent) => {
    const known = new Set(props.people.map((person) => person.email.toLowerCase()))
    const withEmail = (intent.guests ?? []).filter((guest): guest is typeof guest & { email: string } => Boolean(guest.email))
    const emails = withEmail.map((guest) => guest.email.toLowerCase())
    const extraGuests: Guest[] = withEmail
      .filter((guest) => !known.has(guest.email.toLowerCase()))
      .map((guest) => ({ id: guest.email.toLowerCase(), name: guest.name || guest.email, email: guest.email }))
    openCreate(intent.title ?? '', emails, { description: intent.description, guests: extraGuests })
  })
  useContributeNewEntries('calendar', [{ id: 'event', label: core('shell.new.event'), icon: CalendarPlusIcon, onSelect: () => openCreate() }])
  const gotoPicked = (index: number) => {
    const suggestion = model.suggestions[index]
    dispatch({ type: 'findTime', value: { picked: index } })
    if (!suggestion) return
    const day = Math.floor(zoneTable(props.displayZone).instantToLocal(suggestion.startMs) / MS_DAY)
    if (!model.days.includes(day)) dispatch({ type: 'goto', day })
  }
  const createFromSuggestion = () => {
    if (!model.suggestionInterval) return
    loadParser()
    actions.openQuick(model.suggestionInterval, centre(), view.findTime.people)
  }

  const main =
    view.view === 'year' ? (
      <YearView anchorDay={view.anchorDay} today={model.today} occurrences={model.occurrences} onGotoDay={(day) => dispatch({ type: 'gotoView', day, view: 'day' })} onGotoMonth={(day) => dispatch({ type: 'gotoView', day, view: 'month' })} />
    ) : (
      <ScheduleGrid
        {...scheduleView(view.view, props.weekStart, props.prefs)}
        date={formatLocalDate(view.anchorDay)}
        entries={model.entries}
        timeZone={props.displayZone}
        secondTimeZone={view.secondZone}
        locale={locale}
        labels={scheduleLabels(t)}
        selectedKey={view.selectedId}
        draft={quickInterval ? { ...spanOfInterval(quickInterval, props.displayZone), title: parsedQuick?.title || view.quick?.title || '', color: quickColor } : null}
        suggestion={model.suggestionInterval ? spanOfInterval(model.suggestionInterval, props.displayZone) : null}
        newColor={quickColor}
        lanes={model.lanes}
        workHours={{ startMinute: model.workStart, endMinute: model.workEnd, weekdays: props.prefs.workDays }}
        weekNumbers={props.prefs.showWeekNumbers}
        hourHeight={view.hourHeight}
        onSelect={(id) => dispatch({ type: 'select', id })}
        onOpen={actions.open}
        onCreate={actions.createAt}
        onChange={actions.change}
        onDelete={(id) => {
          const occurrence = model.occurrenceMap.get(id)
          if (occurrence) actions.requestDelete(occurrence)
        }}
        onDate={(date) => dispatch({ type: 'goto', day: dayOfIso(date) })}
        onOpenDay={(date) => dispatch({ type: 'gotoView', day: dayOfIso(date), view: 'day' })}
        onAction={(id, action) => {
          const occurrence = model.occurrenceMap.get(id)
          if (occurrence) actions.rsvp(occurrence, action === 'accepted' ? 'accepted' : 'declined')
        }}
      />
    )

  const sidebar = (
    <Sidebar
      calendars={model.state.calendars}
      anchorDay={view.anchorDay}
      today={model.today}
      findTimeOpen={view.findTime.open}
      canFindTime={props.people.length > 0}
      onFindTime={() => {
        closeNav()
        dispatch({ type: 'findTime', value: { open: !view.findTime.open, picked: null } })
      }}
      onPick={(day) => {
        closeNav()
        dispatch({ type: 'goto', day })
      }}
      onMonth={(day) => dispatch({ type: 'goto', day })}
      onToggle={(id, visible) => {
        store.setCalendarVisible(id, visible)
        if (id === BIRTHDAYS_ID) rememberBirthdays(visible)
      }}
    />
  )

  return (
    <CalendarEnvContext.Provider value={env}>
      <div data-slot="calendar" className="flex h-full flex-col overflow-hidden bg-background text-foreground">
        {navSlot ? createPortal(sidebar, navSlot) : null}
        <Header
          title={title}
          view={view.view}
          canUndo={undoable}
          canRedo={model.state.redoStack.length > 0}
          secondZone={view.secondZone}
          zones={props.zones}
          onView={(next) => dispatch({ type: 'view', view: next })}
          onPrev={() => dispatch({ type: 'goto', day: stepAnchor(view.view, view.anchorDay, -1) })}
          onNext={() => dispatch({ type: 'goto', day: stepAnchor(view.view, view.anchorDay, 1) })}
          onToday={() => dispatch({ type: 'goto', day: model.today })}
          onUndo={() => store.undo()}
          onRedo={() => store.redo()}
          onSecondZone={(zone) => dispatch({ type: 'secondZone', value: zone })}
          onShortcuts={() => dispatch({ type: 'shortcuts', value: true })}
          onSettings={() => setSettingsOpen(true)}
        />
        {settingsOpen ? <SettingsDialog settings={props.settings} zones={props.zones} onClose={() => setSettingsOpen(false)} /> : null}
        <div className="flex min-h-0 flex-1">
          <div ref={mainRef} className="relative flex min-w-0 flex-1 flex-col overflow-hidden outline-none" tabIndex={-1}>
            {main}
            {props.isSample && !phone ? <span className="pointer-events-none absolute right-3 bottom-2 z-8 rounded-sm bg-muted px-2 text-xs text-muted-foreground">{t('cal.sampleBanner')}</span> : null}
          </div>
          {view.findTime.open ? (
            <FindTimePanel
              directory={props.people}
              onSearch={props.onSearchPeople}
              selected={view.findTime.people}
              duration={view.findTime.duration}
              relax={view.findTime.relax}
              suggestions={model.suggestions}
              picked={view.findTime.picked}
              onPeople={(ids) => dispatch({ type: 'findTime', value: { people: ids, picked: null } })}
              onDuration={(minutes) => dispatch({ type: 'findTime', value: { duration: minutes, picked: null } })}
              onRelax={(relax) => dispatch({ type: 'findTime', value: { relax, picked: null } })}
              onPick={gotoPicked}
              onCreate={createFromSuggestion}
              onClose={() => dispatch({ type: 'findTime', value: { open: false, picked: null } })}
            />
          ) : null}
        </div>
        {popover || view.quick || view.editor || view.scope || view.deleting || view.shortcuts ? (
          <PageDialogs
            view={view}
            dispatch={dispatch}
            model={model}
            actions={actions}
            people={props.people}
            displayZone={props.displayZone}
            myEmail={props.myEmail}
            myAddresses={props.myAddresses}
            parsedQuick={parsedQuick}
            quickInterval={quickInterval}
            editing={editing}
            popover={popover}
          />
        ) : null}
        <div className="sr-only" role="status" aria-live="polite">
          {view.announcement}
        </div>
      </div>
    </CalendarEnvContext.Provider>
  )
}
