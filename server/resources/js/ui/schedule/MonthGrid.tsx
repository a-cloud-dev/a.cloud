import { useRef, useState, useSyncExternalStore, type KeyboardEvent, type RefObject } from 'react'
import { useT } from '@/i18n'
import { cn } from '../cn'
import { useElementSize } from '../hooks/useElementSize'
import { RowButton } from '../kit/RowButton'
import { ENTRY_LINE } from '../theme/entryFill'
import { SIGNAL_BG } from '../theme/signal'
import { useScheduleText } from './context'
import { byStart, intervalOfSpan, spokenTitle, type Item } from './items'
import { previewOf, type Cell, type Emit, type MachineState } from './machine'
import { dayNumberOf, isoWeekNumber, isoWeekday, zoneTable, ymdOfDay } from './time'
import { layoutMonthWeek } from './month'
import { AlsoBars, CheckMark, chipClass, EntryIcon } from './chip'
import { clamp } from './geometry'
import { useGridInteraction } from './gridInteraction'
import { MorePopover, type MoreAsked } from './MorePopover'
import { weekdayShown } from './range'
import type { ScheduleDraft } from './types'
import { useWheel } from './useWheel'

type Props = {
  weekStarts: readonly number[]
  anchorMonth: number
  now: number
  items: readonly Item[]
  itemMap: ReadonlyMap<string, Item>
  selectedId: string | null
  compact: boolean
  hiddenWeekdays: readonly number[]
  weekNumbers: boolean
  draft: ScheduleDraft | null
  canCreate: boolean
  canChange: boolean
  onEmit: (emit: Emit) => void
  onGotoDay: (day: number) => void
  onTurn?: (step: 1 | -1) => void
  onOpen: (key: string) => void
  onItemKey: (item: Item, event: KeyboardEvent<HTMLElement>) => void
  rootRef: RefObject<HTMLDivElement | null>
}

const HEADER_PX = 30
const LINE_PX = 24

export function MonthGrid({ rootRef, ...props }: Props) {
  const { fmt, zone } = useScheduleText()
  const t = useT()
  const { items, itemMap } = props
  const weeksRef = useRef<HTMLDivElement>(null)
  const size = useElementSize(weeksRef)
  const [more, askMore] = useState<MoreAsked | null>(null)
  const rowHeight = props.weekStarts.length > 0 ? size.height / props.weekStarts.length : 100
  const capacity = props.compact ? 3 : Math.max(1, Math.floor((rowHeight - HEADER_PX) / LINE_PX))
  const first = props.weekStarts[0] ?? 0
  const shown = Array.from({ length: 7 }, (_, column) => column).filter((column) => weekdayShown(first + column, props.hiddenWeekdays))
  const count = shown.length
  const ofDay = (day: number) => items.filter((item) => item.startDay <= day && item.endDay > day)
  const posOf = (column: number) => shown.indexOf(column)
  const spanOf = (from: number, to: number): [number, number] | null => {
    const inside = shown.filter((column) => column >= from && column <= to)
    const head = inside[0]
    const tail = inside[inside.length - 1]
    return head === undefined || tail === undefined ? null : [head, tail]
  }
  const numbers = !props.compact && props.weekNumbers
  const today = dayNumberOf(zoneTable(zone).instantToLocal(props.now))
  const month = ymdOfDay(props.anchorMonth).month
  const itemTop = props.compact ? 24 : HEADER_PX
  const lineHeight = props.compact ? 10 : LINE_PX
  const interaction = useGridInteraction({
    zone,
    hourHeight: 48,
    items: itemMap,
    canCreate: props.canCreate,
    canChange: props.canChange,
    rootRef,
    scrollRef: null,
    topInset: () => 0,
    cellAt: (clientX, clientY, state: MachineState): Cell => {
      const area = weeksRef.current?.getBoundingClientRect()
      if (!area || props.weekStarts.length === 0) return { minute: 0, allDay: true }
      const row = clamp(Math.floor((clientY - area.top) / (area.height / props.weekStarts.length)), 0, props.weekStarts.length - 1)
      const offset = numbers ? 36 : 0
      const visual = clamp(Math.floor(((clientX - area.left - offset) / (area.width - offset)) * count), 0, count - 1)
      const day = (props.weekStarts[row] ?? first) + (shown[visual] ?? 0)
      const allDay = state.kind === 'pressed' ? (state.target.kind === 'slot' ? true : state.target.kind === 'event' ? state.target.interval.allDay : true) : state.kind === 'moving' ? state.base.allDay : true
      return { minute: day * 1440, allDay }
    },
    onEmit: props.onEmit,
  })
  const sorted = items.filter((item) => item.startDay < first + props.weekStarts.length * 7 && item.endDay > first).sort(byStart)
  const tabbableId = sorted.some((item) => item.key === props.selectedId) ? props.selectedId : (sorted[0]?.key ?? null)
  const live = useSyncExternalStore(interaction.store.subscribe, () => previewOf(interaction.store.get()), () => null)
  const ghost = live ?? (props.draft ? intervalOfSpan(props.draft, zone) : null)

  useWheel(rootRef, { onTurn: props.onTurn })

  const columns = { gridTemplateColumns: numbers ? `2.25rem repeat(${count}, minmax(0, 1fr))` : `repeat(${count}, minmax(0, 1fr))` }
  const cellColumns = { gridTemplateColumns: `repeat(${count}, minmax(0, 1fr))` }
  return (
    <div
      ref={rootRef}
      className="flex h-full min-h-0 touch-pan-y flex-col bg-background select-none"
      role="grid"
      aria-label={fmt.monthYear(props.anchorMonth)}
      {...interaction.handlers}
      onKeyDown={(event) => {
        const id = event.target instanceof Element ? event.target.closest('[data-occ]')?.getAttribute('data-occ') : null
        const item = id ? itemMap.get(id) : undefined
        if (item) props.onItemKey(item, event)
      }}
    >
      <div className="grid flex-none border-b border-border py-1.5" style={columns} role="row">
        {numbers ? <span /> : null}
        {shown.map((index) => first + index).map((day) => (
          <div key={day} role="columnheader" className="text-center text-xs font-medium tracking-wide text-subtle uppercase">
            {fmt.weekdayShort(day)}
          </div>
        ))}
      </div>
      <div ref={weeksRef} className="flex min-h-0 flex-1 flex-col">
        {props.weekStarts.map((weekFirst) => {
          const week = layoutMonthWeek(items, weekFirst, capacity)
          return (
            <div key={weekFirst} className="grid min-h-0 flex-1 border-b border-border" style={{ gridTemplateColumns: numbers ? '2.25rem 1fr' : '1fr' }} role="row">
              {numbers ? <div className="pt-2 pr-1 text-right text-xs text-subtle">{isoWeekNumber(weekFirst + 3)}</div> : null}
              <div className="relative grid" style={cellColumns} data-zone="month">
                {shown.map((column) => {
                  const day = weekFirst + column
                  const ymd = ymdOfDay(day)
                  const isToday = day === today
                  return (
                    <div
                      key={day}
                      role="gridcell"
                      className={cn('border-l border-border pt-0.5 text-center', isoWeekday(day) >= 6 && 'bg-sidebar', ymd.month !== month && 'text-subtle')}
                    >
                      <RowButton
                        className={cn('inline-flex h-6 min-h-0! w-auto min-w-6 justify-center px-1.5 text-xs', ymd.month !== month && 'text-subtle', isToday && 'h-6 w-6 min-h-0! min-w-6 rounded-md bg-primary p-0 font-medium text-primary-foreground hover:bg-primary')}
                        onClick={() => props.onGotoDay(day)}
                        aria-label={t.plural('plugin.calendar.cell', week.totals[column] ?? 0, { day: ymd.day === 1 ? `${fmt.dayMonth(day)}, ${fmt.weekdayLong(day)}` : fmt.dayLong(day) })}
                      >
                        {ymd.day === 1 ? fmt.dayMonth(day) : ymd.day}
                      </RowButton>
                      {week.bars
                        .map((bar) => ({ bar, span: spanOf(bar.fromColumn, bar.toColumn) }))
                        .filter(({ span }) => span !== null && span[0] === column)
                        .map(({ bar, span }) => {
                          const { key, entry, startMs, endMs, startDay, endDay } = bar.item
                          const title = entry.title || t('plugin.calendar.untitled')
                          const visibleSpan = (span ? posOf(span[1]) - posOf(span[0]) : 0) + 1
                          return (
                            <div
                              key={`${key}@${bar.fromColumn}`}
                              role="button"
                              tabIndex={tabbableId === key ? 0 : -1}
                              data-occ={key}
                              data-focus={key}
                              className={cn(chipClass(bar.item, props.selectedId === key), 'h-4.5 text-left text-xs leading-4.5 font-medium', props.compact ? 'h-1.5' : 'overflow-visible px-1.5 after:absolute after:inset-x-0 after:-inset-y-0.75', bar.continuesBefore && 'rounded-l-none', bar.continuesAfter && 'rounded-r-none')}
                              style={{ top: itemTop + bar.lane * lineHeight, left: `calc(${(posOf(column) / count) * 100}% + 2px)`, width: `calc(${(visibleSpan / count) * 100}% - 4px)` }}
                              title={title}
                              aria-label={`${spokenTitle(entry, t)}, ${fmt.dateTimeRange(startMs, endMs, entry.allDay, startDay, endDay)}`}
                            >
                              {props.compact ? null : <span className="block truncate">{entry.check ? <CheckMark check={entry.check} /> : null}<EntryIcon icon={entry.icon} />{title}</span>}
                              <AlsoBars signals={entry.also} />
                            </div>
                          )
                        })}
                      {week.lines
                        .filter((line) => line.column === column)
                        .map((line) => {
                          const { key, entry, startMs, isPast } = line.item
                          const title = entry.title || t('plugin.calendar.untitled')
                          return (
                            <div
                              key={`${key}@${line.column}`}
                              role="button"
                              tabIndex={tabbableId === key ? 0 : -1}
                              data-occ={key}
                              data-focus={key}
                              className={cn('@container/entry absolute box-border flex h-4.5 cursor-pointer items-center gap-1.5 rounded-sm px-1 text-xs leading-4.5 outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/60', isPast && 'text-muted-foreground', entry.declined && 'text-muted-foreground line-through', props.selectedId === key && 'ring-2 ring-primary', props.compact ? 'h-2 overflow-hidden px-0' : 'after:absolute after:inset-x-0 after:-inset-y-0.75')}
                              style={{ top: itemTop + line.lane * lineHeight, left: `calc(${(posOf(line.column) / count) * 100}% + 2px)`, width: `calc(${100 / count}% - 4px)` }}
                              title={`${title}\n${fmt.time(startMs)}`}
                              aria-label={spokenTitle({ ...entry, title: `${fmt.timeTight(startMs)} ${title}` }, t)}
                            >
                              {entry.check && !props.compact ? <CheckMark check={entry.check} className="mr-0" /> : <span className={cn('size-2 flex-none rounded-full', entry.declined || entry.state !== 'firm' ? ENTRY_LINE[entry.color] : SIGNAL_BG[entry.color], isPast && 'opacity-60', props.compact && 'size-1.5')} />}
                              {props.compact ? null : (
                                <>
                                  <span className="flex-none text-subtle">{fmt.timeTight(startMs)}</span>
                                  {' '}
                                  <span className="truncate font-medium"><EntryIcon icon={entry.icon} className="size-3 @max-[7rem]/entry:hidden" />{title}</span>
                                </>
                              )}
                            </div>
                          )
                        })}
                      {!props.compact && (week.more[column] ?? 0) > 0 ? (
                        <RowButton
                          className="absolute min-h-0 px-1.5 text-xs font-medium text-muted-foreground"
                          style={{ top: itemTop + (capacity - 1) * lineHeight, left: `calc(${(posOf(column) / count) * 100}% + 2px)`, width: `calc(${100 / count}% - 4px)` }}
                          aria-haspopup="dialog"
                          data-rest={JSON.stringify(ofDay(weekFirst + column).map(({ key }) => key))}
                          onClick={(event) => askMore({ day: weekFirst + column, items: ofDay(weekFirst + column), target: event.currentTarget })}
                        >
                          {t('plugin.calendar.more', { n: String(week.more[column] ?? 0) })}
                        </RowButton>
                      ) : null}
                    </div>
                  )
                })}
                {ghost
                  ? shown.map((column) =>
                      weekFirst + column >= Math.floor(ghost.start / 1440) && weekFirst + column <= Math.floor((ghost.end - 1) / 1440) ? <div key={column} data-draft className="pointer-events-none absolute inset-y-0 z-3 bg-selected/50 ring-2 ring-primary ring-inset" style={{ left: `${(posOf(column) / count) * 100}%`, width: `${100 / count}%` }} aria-hidden="true" /> : null,
                    )
                  : null}
              </div>
            </div>
          )
        })}
      </div>
      <MorePopover asked={more} onOpen={props.onOpen} onGotoDay={props.onGotoDay} onClose={() => askMore(null)} />
    </div>
  )
}
