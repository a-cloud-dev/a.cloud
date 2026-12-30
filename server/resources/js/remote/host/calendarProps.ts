import type { PropsOf } from '@a-cloud/ui/contract'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import type { ScheduleEntry, ScheduleGridProps, ScheduleSpan, ScheduleWorkHours } from '@/ui/ScheduleGrid'

type Given = PropsOf<'Calendar'>
export type Entry = Given['entries'][number]
type Hours = NonNullable<Given['workHours']>

const MOST_DAYS = 7

export const spanOf = ({ start, end, allDay }: { start: string; end: string; allDay?: boolean }): ScheduleSpan => ({ start, end, allDay: allDay ?? false })

export const entryOf = (entry: Entry, changes: boolean): ScheduleEntry => ({
  ...spanOf(entry),
  key: entry.id,
  title: entry.title,
  icon: entry.icon && PLUGIN_ICON_GLYPHS[entry.icon],
  color: entry.signal ?? 'blue',
  state: entry.state ?? 'firm',
  editable: changes && (entry.editable ?? true),
  declined: entry.declined,
  detail: entry.detail,
  also: entry.also,
  check: entry.check,
  lanes: entry.lanes,
})

function hoursOf(given: Hours): ScheduleWorkHours {
  const all = Array.isArray(given) ? given : [given]
  return Object.fromEntries([1, 2, 3, 4, 5, 6, 7].map((weekday) => [weekday, all.filter(({ weekdays }) => weekdays.includes(weekday)).map(({ from, to }) => [from, to] as const)]))
}

export const drawnFrom = (props: Given) =>
  ({
    view: props.view,
    timeZone: props.timeZone ?? Intl.DateTimeFormat().resolvedOptions().timeZone,
    secondTimeZone: props.secondTimeZone,
    suggestion: props.suggestion ? spanOf(props.suggestion) : null,
    newColor: props.newSignal,
    lanes: props.lanes?.map(({ id, name, note, signal, open, busy }) => ({ key: id, name, note, color: signal ?? 'gray', open: open ?? [], busy: busy.map(({ start, end, tentative }) => ({ start, end, tentative: tentative ?? false })) })),
    sideBySide: props.sideBySide,
    counts: props.counts,
    weekStart: props.weekStart,
    hiddenWeekdays: props.hiddenWeekdays,
    workHours: props.workHours ? hoursOf(props.workHours) : undefined,
    weekNumbers: props.weekNumbers,
    dayCount: props.view === 'day' ? Math.min(props.days ?? 1, MOST_DAYS) : props.days,
    phoneDays: props.phoneDays,
    pager: props.pager,
    clock: props.clock,
  }) satisfies Partial<ScheduleGridProps>
