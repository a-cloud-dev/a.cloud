import { useEffect, useEffectEvent, useLayoutEffect, useRef, useState, type KeyboardEvent, type RefObject } from 'react'
import { useT } from '@/i18n'
import { cn } from '../cn'
import { useElementSize } from '../hooks/useElementSize'
import { RowButton } from '../kit/RowButton'
import type { Signal } from '../theme/signal'
import { useScheduleText } from './context'
import { byStart, type Item } from './items'
import type { Emit } from './machine'
import { isoWeekday, isoWeekNumber, MS_DAY, MS_HOUR, zoneTable } from './time'
import { packBars } from './bars'
import { dayShape } from './day'
import { layoutDays } from './dayLayout'
import { layoutLanes, packLanes } from './lanes'
import { PeopleHead } from './PeopleHead'
import { AllDayRow, COLLAPSED_LANES } from './AllDayRow'
import { DayColumns } from './DayColumns'
import { takeDraft, takeDraftBar, withDraft } from './draftPlace'
import { AllDayGhosts, TimedGhosts } from './Ghosts'
import { useGridInteraction } from './gridInteraction'
import { MorePopover, type MoreAsked } from './MorePopover'
import { openingMinute } from './opening'
import { clamp, gutterColumns, MINUTES_PER_DAY } from './geometry'
import type { ScheduleDraft, ScheduleLane, ScheduleSpan, ScheduleWorkHours } from './types'

type Props = {
  days: readonly number[]
  now: number
  items: readonly Item[]
  itemMap: ReadonlyMap<string, Item>
  hourHeight: number
  selectedId: string | null
  draft: ScheduleDraft | null
  suggestion: ScheduleSpan | null
  newColor: Signal
  lanes: readonly ScheduleLane[]
  sideBySide: boolean
  secondZone: string | null
  workHours: ScheduleWorkHours
  scrollKey: string
  showWeek: boolean
  canCreate: boolean
  canChange: boolean
  onEmit: (emit: Emit) => void
  onGotoDay: (day: number) => void
  onOpen: (key: string) => void
  onItemKey: (item: Item, event: KeyboardEvent<HTMLElement>) => void
  rootRef: RefObject<HTMLDivElement | null>
}

const TITLE_PX = 20
const READABLE_PX = 40
const PERSON_PX = 144

export function TimeGrid({ rootRef, ...props }: Props) {
  const { hourHeight, items, itemMap, now } = props
  const people = props.sideBySide ? props.lanes : []
  const days = people.length > 0 ? people.map(() => props.days[0] ?? 0) : props.days
  const { fmt, zone } = useScheduleText()
  const t = useT()
  const scrollRef = useRef<HTMLDivElement>(null)
  const headRef = useRef<HTMLDivElement>(null)
  const daysRef = useRef<HTMLDivElement>(null)
  const [expanded, setExpanded] = useState(false)
  const [more, askMore] = useState<MoreAsked | null>(null)
  const daysSize = useElementSize(daysRef)
  const dayWidth = daysSize.width / Math.max(1, days.length)
  const titleLength = (TITLE_PX / hourHeight) * 60
  const room = { minLength: titleLength, titleLength, capacity: dayWidth > 0 ? Math.floor(dayWidth / READABLE_PX) : Infinity }
  const drawn = withDraft(items, props.draft, zone, now)
  const { layouts, places } = takeDraft(people.length > 0 ? layoutLanes(drawn, people, zone, days[0] ?? 0, room) : layoutDays(drawn, zone, days, room))
  const whole = props.draft?.allDay ? drawn : items
  const { bars, lane } = takeDraftBar(people.length > 0 ? packLanes(whole, people, days[0] ?? 0) : packBars(whole, days[0] ?? 0, (days[days.length - 1] ?? 0) + 1))
  const interaction = useGridInteraction({
    zone,
    hourHeight,
    items: itemMap,
    canCreate: props.canCreate,
    canChange: props.canChange,
    rootRef,
    scrollRef,
    topInset: () => headRef.current?.getBoundingClientRect().bottom ?? 0,
    cellAt: (clientX, clientY) => {
      const area = daysRef.current?.getBoundingClientRect()
      const head = headRef.current?.getBoundingClientRect()
      if (!area || !head || days.length === 0) return { minute: 0, allDay: false }
      const index = clamp(Math.floor((clientX - area.left) / (area.width / days.length)), 0, days.length - 1)
      const allDay = clientY < head.bottom
      const minuteOfDay = clamp(((clientY - area.top) / hourHeight) * 60, 0, MINUTES_PER_DAY - 0.001)
      return { minute: (days[index] ?? 0) * MINUTES_PER_DAY + (allDay ? 0 : minuteOfDay), allDay }
    },
    onEmit: props.onEmit,
  })
  const sorted = items.filter((item) => item.startDay <= (days[days.length - 1] ?? 0) && item.endDay > (days[0] ?? 0)).sort(byStart)
  const tabbableId = sorted.some((item) => item.key === props.selectedId) ? props.selectedId : (sorted[0]?.key ?? null)
  const todayDay = Math.floor(zoneTable(zone).instantToLocal(now) / MS_DAY)
  const todayIndex = days.indexOf(todayDay)
  const nowMinute = (zoneTable(zone).instantToLocal(now) - todayDay * MS_DAY) / 60_000
  const firstDay = days[0] ?? 0
  const columns = { gridTemplateColumns: `repeat(${days.length}, minmax(0, 1fr))` }
  const scrollToOpening = useEffectEvent(() => {
    if (scrollRef.current) scrollRef.current.scrollTop = (openingMinute(todayIndex < 0 ? null : nowMinute, props.workHours[isoWeekday(todayDay)] ?? []) / 60) * hourHeight
  })
  useEffect(() => scrollToOpening(), [props.scrollKey])
  const drawnHeight = useRef(hourHeight)
  useLayoutEffect(() => {
    const scroller = scrollRef.current
    const before = drawnHeight.current
    drawnHeight.current = hourHeight
    if (!scroller || before === hourHeight) return
    const middle = (scroller.clientHeight - (headRef.current?.offsetHeight ?? 0)) / 2
    scroller.scrollTop = ((scroller.scrollTop + middle) * hourHeight) / before - middle
  }, [hourHeight])
  const wide = people.length > 0 ? { minWidth: people.length * PERSON_PX } : undefined
  const secondBase = zoneTable(zone).localToInstant(firstDay * MS_DAY)

  return (
    <div
      ref={rootRef}
      className="relative flex h-full min-h-0 flex-col bg-background outline-none select-none touch-pan-y"
      role="grid"
      aria-label={t('plugin.calendar.grid', { range: fmt.rangeTitle(firstDay, days[days.length - 1] ?? firstDay) })}
      aria-colcount={days.length}
      aria-rowcount={3}
      {...interaction.handlers}
      onKeyDown={(event) => {
        const id = event.target instanceof Element ? event.target.closest('[data-occ]')?.getAttribute('data-occ') : null
        const item = id ? itemMap.get(id) : undefined
        if (item) props.onItemKey(item, event)
      }}
    >
      <div ref={scrollRef} className={cn('scroll-thin relative min-h-0 flex-1 overflow-y-scroll overscroll-contain', wide ? 'overflow-x-auto' : 'overflow-x-hidden')}>
        <div ref={headRef} className="sticky top-0 z-6 bg-background" style={wide} role="rowgroup">
          <div className="grid border-b border-border" style={gutterColumns(props.secondZone !== null)} role="row">
            <div className="flex items-end justify-center pb-2 text-xs text-subtle">{props.showWeek ? t('plugin.calendar.week', { n: String(isoWeekNumber(firstDay)) }) : null}</div>
            <div className="grid" style={columns}>
              {people.length > 0 ? <PeopleHead people={people} /> : days.map((day) => {
                const shape = dayShape(zone, day)
                return (
                  <div key={day} role="columnheader" aria-label={fmt.dayLong(day)} className="flex min-w-0 flex-col items-center gap-0.5 py-1.5">
                    <span className={cn('text-xs font-medium tracking-wide text-subtle uppercase', day === todayDay && 'text-primary')}>{fmt.weekdayShort(day)}</span>
                    <RowButton
                      className={cn('size-8 min-h-0 w-8 justify-center rounded-md p-0 text-md', day === todayDay && 'bg-primary font-medium text-primary-foreground hover:bg-primary')}
                      onClick={() => props.onGotoDay(day)}
                      aria-label={fmt.dayLong(day)}
                    >
                      {fmt.dayNumber(day)}
                    </RowButton>
                    {shape.lengthMinutes !== 1440 ? <span className="rounded-sm bg-muted px-1.5 text-xs text-muted-foreground">{shape.lengthMinutes < 1440 ? t('plugin.calendar.shortDay') : t('plugin.calendar.longDay')}</span> : null}
                  </div>
                )
              })}
            </div>
          </div>
          <AllDayRow
            second={props.secondZone !== null}
            days={people.length > 0 ? days.map((day, column) => day + column) : days}
            names={people.length > 0 ? people.map(({ name }) => name) : undefined}
            bars={bars}
            selectedId={props.selectedId}
            expanded={expanded || (lane ?? 0) >= COLLAPSED_LANES}
            onToggle={() => setExpanded(!expanded)}
            tabbableId={tabbableId}
            ghostLane={lane}
            ghost={<AllDayGhosts lane={lane} days={props.days} store={interaction.store} items={itemMap} newColor={props.newColor} draft={props.draft} />}
          />
        </div>
        <div className="relative grid" role="row" style={{ ...gutterColumns(props.secondZone !== null), height: 24 * hourHeight, ...wide }}>
          <div className={wide ? 'sticky left-0 z-5 bg-background' : 'relative'} aria-hidden="true">
            {Array.from({ length: 23 }, (_, index) => index + 1).map((hour) => (
              <span key={hour} className="absolute right-2 -translate-y-1/2 text-xs whitespace-nowrap text-subtle tabular-nums" style={{ top: hour * hourHeight }}>
                {fmt.hourLabel(hour)}
              </span>
            ))}
            {props.secondZone
              ? Array.from({ length: 23 }, (_, index) => index + 1).map((hour) => (
                  <span key={hour} className="absolute left-1 -translate-y-1/2 text-xs whitespace-nowrap text-subtle tabular-nums" style={{ top: hour * hourHeight }}>
                    {fmt.hourLabelIn(secondBase + hour * MS_HOUR, props.secondZone ?? zone)}
                  </span>
                ))
              : null}
          </div>
          <div ref={daysRef} className="relative">
            {Array.from({ length: 23 }, (_, index) => index + 1).map((hour) => (
              <div key={hour} className="pointer-events-none absolute inset-x-0 border-t border-border" style={{ top: hour * hourHeight }} />
            ))}
            <DayColumns
              days={days}
              layouts={layouts}
              hourHeight={hourHeight}
              dayWidth={dayWidth}
              onMore={askMore}
              selectedId={props.selectedId}
              tabbableId={tabbableId}
              store={interaction.store}
              lanes={props.lanes}
              sideBySide={people.length > 0}
              workHours={props.workHours}
            />
            {todayIndex >= 0 ? (
              <div
                className="pointer-events-none absolute z-4 h-0 border-t-2 border-destructive before:absolute before:-top-1.5 before:-left-1.5 before:size-2.5 before:rounded-full before:bg-destructive"
                style={{ top: (nowMinute / 60) * hourHeight, left: `${(todayIndex / days.length) * 100}%`, width: people.length > 0 ? '100%' : `${100 / days.length}%` }}
                aria-hidden="true"
              />
            ) : null}
            <TimedGhosts places={places} days={days} store={interaction.store} items={itemMap} newColor={props.newColor} draft={props.draft} suggestion={props.suggestion} hourHeight={hourHeight} />
          </div>
        </div>
      </div>
      <MorePopover asked={more} onOpen={props.onOpen} onGotoDay={props.onGotoDay} onClose={() => askMore(null)} />
    </div>
  )
}

