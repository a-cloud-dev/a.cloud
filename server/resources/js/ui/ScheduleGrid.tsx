import { Suspense, use } from 'react'
import { useT } from '@/i18n'
import { useFocusRegistry } from './hooks/useFocusRegistry'
import { useIsPhone } from './hooks/useMediaQuery'
import { useMinuteClock } from './hooks/useMinuteClock'
import { lazyView } from './lazyView'
import { besideEntry } from './schedule/beside'
import { DayPager } from './schedule/DayPager'
import { ScheduleTextContext } from './schedule/context'
import { phoneDays } from './schedule/phoneDays'
import { makeFormatter } from './schedule/format'
import { itemKeyHandler } from './schedule/itemKeys'
import { itemsOf, spanOfInterval } from './schedule/items'
import type { Emit } from './schedule/machine'
import { daysFrom, monthWeekStarts, timeGridDays, weekdayShown } from './schedule/range'
import { ensureTemporal, Temporal } from './schedule/temporal'
import { dayNumberOf, dayOfIso, formatLocalDate, zoneTable } from './schedule/time'
import { TimeGrid } from './schedule/TimeGrid'
import type { ScheduleAnchor, ScheduleGridProps, ScheduleLane, ScheduleWorkHours } from './schedule/types'

export type { ScheduleAction, ScheduleAnchor, ScheduleChange, ScheduleDraft, ScheduleEntry, ScheduleGridProps, ScheduleLane, ScheduleSpan, ScheduleView, ScheduleWorkHours } from './schedule/types'

const MonthGrid = lazyView(() => import('./schedule/MonthGrid').then((module) => module.MonthGrid), null)
const EntryList = lazyView(() => import('./schedule/EntryList').then((module) => module.EntryList), null)

const LIST_DAYS = 14
const SLOT_MINUTES = 30
const SLOT_LENGTH = 60
const DAY_MINUTES = 1440
const NO_LANES: readonly ScheduleLane[] = []
const NO_WEEKDAYS: readonly number[] = []
const WORK_HOURS: ScheduleWorkHours = { startMinute: 540, endMinute: 1080, weekdays: [1, 2, 3, 4, 5] }

export function ScheduleGrid(props: ScheduleGridProps) {
  return (
    <Suspense fallback={null}>
      <Schedule {...props} />
    </Suspense>
  )
}

function Schedule(props: ScheduleGridProps) {
  if (!Temporal) use(ensureTemporal())
  const phone = useIsPhone()
  const now = useMinuteClock()
  const registry = useFocusRegistry()
  const t = useT()
  const { view, timeZone: zone, weekStart = 1, hiddenWeekdays = NO_WEEKDAYS, selectedKey = null, newColor = 'blue', onCreate, onChange, onOpen } = props
  const anchor = dayOfIso(props.date)
  const today = dayNumberOf(zoneTable(zone).instantToLocal(now))
  const items = itemsOf(props.entries, zone)
  const itemMap = new Map(items.map((item) => [item.key, item]))
  const text = { fmt: makeFormatter(props.locale, zone), zone }
  const openItem = (key: string, at: ScheduleAnchor) => onOpen?.(key, besideEntry(key, at))
  const onItemKey = itemKeyHandler({ items, zone, registry, onSelect: props.onSelect, onOpen: openItem, onChange, onDelete: props.onDelete })
  const onEmit = (emit: Emit, at: ScheduleAnchor) => {
    if (emit.kind === 'click-event') openItem(emit.id, at)
    else if (emit.kind === 'create') onCreate?.(spanOfInterval(emit.interval, zone), at)
    else if (emit.kind === 'move') onChange?.(emit.id, spanOfInterval(emit.interval, zone), { kind: 'move', copy: emit.copy })
    else if (emit.kind === 'resize') onChange?.(emit.id, spanOfInterval(emit.interval, zone), { kind: 'resize', copy: false })
    else if (emit.kind === 'click-slot') {
      const { allDay, minute } = emit.cell
      const start = Math.floor(minute / (allDay ? DAY_MINUTES : SLOT_MINUTES)) * (allDay ? DAY_MINUTES : SLOT_MINUTES)
      onCreate?.(spanOfInterval({ start, end: start + (allDay ? DAY_MINUTES : SLOT_LENGTH), allDay }, zone), at)
    }
  }
  const shared = { now, items, itemMap, selectedId: selectedKey, canCreate: onCreate !== undefined, canChange: onChange !== undefined, onEmit, onItemKey, register: registry.register }
  const openDay = (day: number) => props.onOpenDay?.(formatLocalDate(day))

  if (view === 'list') {
    const days = daysFrom(anchor, props.dayCount ?? LIST_DAYS)
    return (
      <ScheduleTextContext value={text}>
        <EntryList days={days} today={today} items={items} emptyText={t('plugin.calendar.empty')} onOpen={openItem} onAction={props.onAction} />
      </ScheduleTextContext>
    )
  }
  if (view === 'month') {
    const hidden = daysFrom(anchor, 7).some((day) => weekdayShown(day, hiddenWeekdays)) ? hiddenWeekdays : NO_WEEKDAYS
    return (
      <ScheduleTextContext value={text}>
        <div className="flex h-full flex-col">
          <div className={phone ? 'h-75 flex-none' : 'min-h-0 flex-1'}>
            <MonthGrid
              {...shared}
              weekStarts={monthWeekStarts(anchor, weekStart)}
              anchorMonth={anchor}
              compact={phone}
              hiddenWeekdays={hidden}
              weekNumbers={props.weekNumbers ?? false}
              onGotoDay={phone ? (day) => props.onDate?.(formatLocalDate(day)) : openDay}
            />
          </div>
          {phone ? (
            <div className="min-h-0 flex-1 border-t border-border">
              <EntryList days={[anchor]} today={today} items={items} emptyText={t('plugin.calendar.emptyDay')} onOpen={openItem} onAction={props.onAction} />
            </div>
          ) : null}
        </div>
      </ScheduleTextContext>
    )
  }
  const paged = phone && view === 'week' ? phoneDays(anchor, weekStart, hiddenWeekdays) : null
  const days = paged?.days ?? timeGridDays(view, anchor, props.dayCount ?? 1, weekStart, hiddenWeekdays)
  const step = (day: number) => props.onDate?.(formatLocalDate(day))
  return (
    <ScheduleTextContext value={text}>
      {paged ? <DayPager title={text.fmt.rangeTitle(days[0] ?? anchor, days[days.length - 1] ?? anchor)} earlier={t('plugin.calendar.earlier')} later={t('plugin.calendar.later')} onEarlier={() => step(paged.earlier)} onLater={() => step(paged.later)} /> : null}
      <TimeGrid
        {...shared}
        days={days}
        hourHeight={props.hourHeight ?? 48}
        draft={props.draft ?? null}
        suggestion={props.suggestion ?? null}
        newColor={newColor}
        lanes={props.lanes ?? NO_LANES}
        secondZone={props.secondTimeZone ?? null}
        workHours={props.workHours ?? WORK_HOURS}
        scrollKey={`${view}:${days.length}`}
        showWeek={view === 'week' && (props.weekNumbers ?? false)}
        onGotoDay={openDay}
      />
    </ScheduleTextContext>
  )
}
