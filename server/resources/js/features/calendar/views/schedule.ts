import type { ScheduleEntry, ScheduleGridProps, ScheduleLabels, ScheduleLane } from '@/ui/ScheduleGrid'
import type { ScheduleAction } from '@/ui/ScheduleGrid'
import { workingIntervals } from '../engine/availability'
import type { BusyInterval, Person } from '../engine/model'
import type { Occurrence } from '../engine/occurrence'
import { formatLocalDate } from '../engine/time'
import type { CalendarTranslator } from '../messages'
import type { CalendarPrefs } from '../state/prefs'
import { hiddenWeekdays, type ViewKind } from '../state/range'
import { laneSignal } from '../ui/FindTimePanel'
import { DEFAULT_COLOR, signalFor } from '../ui/palette'

const iso = (ms: number) => new Date(ms).toISOString()

function stateOf(occurrence: Occurrence): ScheduleEntry['state'] {
  if (occurrence.myStatus === 'needs-action' || occurrence.myStatus === 'tentative' || occurrence.status === 'tentative') return 'tentative'
  if (!occurrence.busy || occurrence.kind === 'travel' || occurrence.kind === 'focus') return 'free'
  return 'firm'
}

export function entriesOf(occurrences: readonly Occurrence[], colors: ReadonlyMap<string, string>, editable: ReadonlySet<string>, t: CalendarTranslator): ScheduleEntry[] {
  const answers: ScheduleAction[] = [
    { id: 'accepted', label: t('cal.rsvp.yes'), icon: 'accept' },
    { id: 'declined', label: t('cal.rsvp.no'), icon: 'decline' },
  ]
  return occurrences.map((occurrence) => ({
    key: occurrence.id,
    title: occurrence.title,
    start: occurrence.allDay ? formatLocalDate(occurrence.startDay) : iso(occurrence.startMs),
    end: occurrence.allDay ? formatLocalDate(occurrence.endDay) : iso(occurrence.endMs),
    allDay: occurrence.allDay,
    color: signalFor(occurrence.color ?? colors.get(occurrence.calendarId) ?? DEFAULT_COLOR),
    state: stateOf(occurrence),
    editable: editable.has(occurrence.calendarId),
    declined: occurrence.myStatus === 'declined',
    detail: occurrence.location,
    bufferMinutes: occurrence.bufferBefore,
    actions: occurrence.myStatus === 'needs-action' ? answers : undefined,
  }))
}

export function laneOf(person: Person, busy: readonly BusyInterval[], fromMs: number, toMs: number): ScheduleLane {
  return {
    key: person.id,
    name: person.name,
    color: laneSignal(person),
    open: workingIntervals(person, fromMs, toMs).map(([start, end]) => ({ start: iso(start), end: iso(end) })),
    busy: busy.filter((item) => item.start < toMs && item.end > fromMs).map((item) => ({ start: iso(item.start), end: iso(item.end), tentative: item.status === 'tentative' })),
  }
}

export function scheduleLabels(t: CalendarTranslator): ScheduleLabels {
  return {
    grid: t('cal.grid'),
    cell: t('cal.gridCell'),
    week: t('cal.week'),
    allDay: t('cal.allDay'),
    more: t('cal.moreCount'),
    untitled: t('cal.noTitle'),
    list: t('cal.view.agenda'),
    empty: t('cal.agenda.empty'),
    emptyDay: t('cal.noEventsDay'),
    clocksForward: t('cal.gap'),
    clocksBack: t('cal.fold'),
    shortDay: t('cal.dstShort'),
    longDay: t('cal.dstLong'),
  }
}

export function scheduleView(view: Exclude<ViewKind, 'year'>, weekStart: number, prefs: CalendarPrefs): Pick<ScheduleGridProps, 'view' | 'dayCount' | 'weekStart' | 'hiddenWeekdays'> {
  const hidden = hiddenWeekdays(view, prefs.showWeekends)
  switch (view) {
    case 'day':
      return { view: 'day', hiddenWeekdays: hidden }
    case '4days':
      return { view: 'day', dayCount: 4, hiddenWeekdays: hidden }
    case 'week':
      return { view: 'week', weekStart, hiddenWeekdays: hidden }
    case 'workweek':
      return { view: 'week', weekStart: 1, hiddenWeekdays: hidden }
    case 'month':
      return { view: 'month', weekStart, hiddenWeekdays: hidden }
    case 'agenda':
      return { view: 'list' }
  }
}
