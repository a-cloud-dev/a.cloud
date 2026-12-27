import { Suspense, use, useRef } from 'react'
import { useLocale, useT } from '@/i18n'
import { useFocusKeys } from './focus'
import { useIsPhone } from './hooks/useMediaQuery'
import { useNow } from './hooks/useNow'
import { lazyView } from './lazyView'
import { Gestures } from './schedule/Gestures'
import { DayPager } from './schedule/DayPager'
import { ScheduleTextContext } from './schedule/context'
import { phoneDays } from './schedule/phoneDays'
import { clockLocale, makeFormatter } from './schedule/format'
import { HOUR_HEIGHT, nextHourHeight } from './schedule/hourHeight'
import { itemKeyHandler } from './schedule/itemKeys'
import { itemsOf, spanOfInterval } from './schedule/items'
import type { Emit } from './schedule/machine'
import { daysFrom, monthWeekStarts, timeGridDays, weekdayShown } from './schedule/range'
import { ensureTemporal, Temporal } from './schedule/temporal'
import { addMonthsToDay, dayNumberOf, dayOfIso, formatLocalDate, zoneTable } from './schedule/time'
import { TimeGrid } from './schedule/TimeGrid'
import type { ScheduleGridProps, ScheduleLane, ScheduleWorkHours } from './schedule/types'

export type { ScheduleEntry, ScheduleGridProps, ScheduleSpan, ScheduleView, ScheduleWorkHours } from './schedule/types'

const MonthGrid = lazyView(() => import('./schedule/MonthGrid').then((module) => module.MonthGrid), null)
const EntryList = lazyView(() => import('./schedule/EntryList').then((module) => module.EntryList), null)

const YearGrid = lazyView(() => import('./schedule/YearGrid').then((module) => module.YearGrid), null)

const LIST_DAYS = 14
const SLOT_MINUTES = 30
const SLOT_LENGTH = 60
const DAY_MINUTES = 1440
const NO_LANES: readonly ScheduleLane[] = []
const NO_WEEKDAYS: readonly number[] = []
const NO_COUNTS: Readonly<Record<string, number>> = {}
const MONTHS_OF_YEAR = 12
const OFFICE = [[540, 1080]] as const
const WORK_HOURS: ScheduleWorkHours = { 1: OFFICE, 2: OFFICE, 3: OFFICE, 4: OFFICE, 5: OFFICE }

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
  const now = useNow()
  const grid = useRef<HTMLDivElement>(null)
  const keys = useFocusKeys(grid)
  const t = useT()
  const locale = useLocale()
  const { view, timeZone: zone, weekStart = 1, hiddenWeekdays = NO_WEEKDAYS, selectedKey = null, newColor = 'blue', onCreate, onChange, onOpen } = props
  const anchor = dayOfIso(props.date)
  const today = dayNumberOf(zoneTable(zone).instantToLocal(now))
  const items = itemsOf(props.entries, zone, now)
  const itemMap = new Map(items.map((item) => [item.key, item]))
  const text = { fmt: makeFormatter(clockLocale(locale, props.clock ?? 'auto'), zone), zone }
  const openItem = (key: string) => onOpen?.(key)
  const onItemKey = itemKeyHandler({ items, zone, keys, onSelect: props.onSelect, onOpen: openItem, onChange, onCheck: props.onCheck, onDelete: props.onDelete })
  const onEmit = (emit: Emit) => {
    if (emit.kind === 'click-event') openItem(emit.id)
    else if (emit.kind === 'create') onCreate?.(spanOfInterval(emit.interval, zone))
    else if (emit.kind === 'move') onChange?.(emit.id, spanOfInterval(emit.interval, zone), { kind: 'move', copy: emit.copy })
    else if (emit.kind === 'resize') onChange?.(emit.id, spanOfInterval(emit.interval, zone), { kind: 'resize', copy: false })
    else if (emit.kind === 'click-slot') {
      const { allDay, minute } = emit.cell
      const start = Math.floor(minute / (allDay ? DAY_MINUTES : SLOT_MINUTES)) * (allDay ? DAY_MINUTES : SLOT_MINUTES)
      onCreate?.(spanOfInterval({ start, end: start + (allDay ? DAY_MINUTES : SLOT_LENGTH), allDay }, zone))
    }
  }
  const shared = { now, items, itemMap, selectedId: selectedKey, canCreate: onCreate !== undefined, canChange: onChange !== undefined, onEmit, onItemKey, onOpen: openItem, rootRef: grid }
  const openDay = (day: number) => props.onOpenDay?.(formatLocalDate(day))

  const show = (day: number) => props.onDate?.(formatLocalDate(day))
  const paged = phone && view === 'week' && (props.phoneDays ?? 3) < 7 ? phoneDays(anchor, weekStart, hiddenWeekdays, props.phoneDays) : null
  const turn = (step: 1 | -1) => {
    if (view === 'month' || view === 'year') show(addMonthsToDay(anchor, step * (view === 'year' ? MONTHS_OF_YEAR : 1)))
    else if (paged) show(step === 1 ? paged.later : paged.earlier)
    else show(anchor + step * (view === 'week' ? 7 : (props.dayCount ?? 1)))
  }
  const { hourHeight = HOUR_HEIGHT, onHourHeight } = props
  const gestures = {
    onCheck: props.onCheck,
    onTurn: phone && view !== 'list' && props.onDate ? turn : undefined,
    onZoom: onHourHeight && (view === 'week' || view === 'day') ? (step: 1 | -1) => onHourHeight(nextHourHeight(hourHeight, step)) : undefined,
  }

  if (view === 'list') {
    const days = daysFrom(anchor, props.dayCount ?? LIST_DAYS)
    return (
      <ScheduleTextContext value={text}>
        <Gestures {...gestures}>
          <EntryList key={anchor} onEnd={props.onListEnd} days={days} today={today} items={items} emptyText={t('plugin.calendar.empty')} onOpen={openItem} onCheck={props.onCheck} onAction={props.onAction} />
        </Gestures>
      </ScheduleTextContext>
    )
  }
  if (view === 'year') {
    const { onOpenMonth } = props
    return (
      <ScheduleTextContext value={text}>
        <Gestures {...gestures}>
          <YearGrid
            anchor={anchor}
            today={today}
            weekStart={weekStart}
            hiddenWeekdays={hiddenWeekdays}
            counts={props.counts ?? NO_COUNTS}
            onMove={show}
            onOpenDay={openDay}
            onOpenMonth={onOpenMonth ? (first) => onOpenMonth(formatLocalDate(first)) : undefined}
          />
        </Gestures>
      </ScheduleTextContext>
    )
  }
  if (view === 'month') {
    const hidden = daysFrom(anchor, 7).some((day) => weekdayShown(day, hiddenWeekdays)) ? hiddenWeekdays : NO_WEEKDAYS
    return (
      <ScheduleTextContext value={text}>
        <Gestures {...gestures}>
          <div className={phone ? 'h-75 flex-none' : 'min-h-0 flex-1'}>
            <MonthGrid
              {...shared}
              draft={props.draft ?? null}
              weekStarts={monthWeekStarts(anchor, weekStart)}
              anchorMonth={anchor}
              compact={phone}
              hiddenWeekdays={hidden}
              weekNumbers={props.weekNumbers ?? false}
              onGotoDay={phone ? show : openDay}
              onTurn={props.onDate ? turn : undefined}
            />
          </div>
          {phone ? (
            <div className="min-h-0 flex-1 border-t border-border">
              <EntryList days={[anchor]} today={today} items={items} emptyText={t('plugin.calendar.emptyDay')} onOpen={openItem} onCheck={props.onCheck} onAction={props.onAction} />
            </div>
          ) : null}
        </Gestures>
      </ScheduleTextContext>
    )
  }
  const days = paged?.days ?? timeGridDays(view, anchor, props.dayCount ?? 1, weekStart, hiddenWeekdays)
  return (
    <ScheduleTextContext value={text}>
      <Gestures {...gestures}>
        {paged && props.pager !== false ? <DayPager title={text.fmt.rangeTitle(days[0] ?? anchor, days[days.length - 1] ?? anchor)} onEarlier={() => show(paged.earlier)} onLater={() => show(paged.later)} /> : null}
        <TimeGrid
          {...shared}
          days={days}
          hourHeight={hourHeight}
          draft={props.draft ?? null}
          suggestion={props.suggestion ?? null}
          newColor={newColor}
          lanes={props.lanes ?? NO_LANES}
          sideBySide={props.sideBySide ?? false}
          secondZone={props.secondTimeZone ?? null}
          workHours={props.workHours ?? WORK_HOURS}
          scrollKey={`${view}:${days.length}`}
          showWeek={view === 'week' && (props.weekNumbers ?? false)}
          onGotoDay={openDay}
        />
      </Gestures>
    </ScheduleTextContext>
  )
}
