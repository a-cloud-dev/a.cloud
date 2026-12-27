import { useSyncExternalStore } from 'react'
import { useT } from '@/i18n'
import { cn } from '../cn'
import { ENTRY_FILL } from '../theme/entryFill'
import type { Signal } from '../theme/signal'
import { LANE_HEIGHT } from './AllDayRow'
import { useScheduleText } from './context'
import { allDaySpan, minuteLabel, previewSegments } from './geometry'
import { intervalOfSpan, type Item } from './items'
import { previewOf, type Interval } from './machine'
import type { Share } from './draftPlace'
import type { MachineStore } from './machineStore'
import type { ScheduleDraft, ScheduleSpan } from './types'

type Common = {
  days: readonly number[]
  store: MachineStore
  items: ReadonlyMap<string, Item>
  newColor: Signal
  draft: ScheduleDraft | null
}

const WHOLE: Share = { left: 0, width: 1 }

const ghostClass = 'pointer-events-none absolute z-5 box-border overflow-hidden rounded-sm px-1.5 pt-0.5 text-xs leading-4 shadow-md'

function useGhost({ store, items, newColor, draft }: Common): { interval: Interval | null; title: string; color: Signal; copy: boolean; isLive: boolean } {
  const { zone } = useScheduleText()
  const t = useT()
  const state = useSyncExternalStore(store.subscribe, store.get, store.get)
  const live = previewOf(state)
  if (!live) return { interval: draft ? intervalOfSpan(draft, zone) : null, title: draft?.title || t('plugin.calendar.untitled'), color: draft?.color ?? newColor, copy: false, isLive: false }
  const entry = state.kind === 'moving' || state.kind === 'resizing' ? items.get(state.id)?.entry : undefined
  return { interval: live, title: entry?.title || t('plugin.calendar.untitled'), color: entry?.color ?? newColor, copy: state.kind === 'moving' && state.copy, isLive: true }
}

export function TimedGhosts(props: Common & { hourHeight: number; places: ReadonlyMap<number, Share>; suggestion: ScheduleSpan | null }) {
  const { fmt, zone } = useScheduleText()
  const { days, hourHeight, places, suggestion } = props
  const ghost = useGhost(props)
  const count = days.length
  const style = (segment: { dayIndex: number; startMinute: number; endMinute: number }, { left, width }: Share = WHOLE) => ({
    top: (segment.startMinute / 60) * hourHeight,
    height: Math.max(18, ((segment.endMinute - segment.startMinute) / 60) * hourHeight - 1),
    left: `${((segment.dayIndex + left) / count) * 100}%`,
    width: `calc(${(width / count) * 100}% - 4px)`,
  })
  return (
    <>
      {ghost.interval && !ghost.interval.allDay
        ? previewSegments(ghost.interval, days).map((segment) => (
            <div key={segment.dayIndex} data-draft className={cn(ghostClass, ENTRY_FILL[ghost.color])} style={style(segment, ghost.isLive ? WHOLE : places.get(days[segment.dayIndex] ?? 0))} aria-hidden="true">
              <span className="block truncate font-medium">
                {ghost.title}
                {ghost.copy ? ' +' : ''}
              </span>
              <span className="block truncate">{`${fmt.timeIn(minuteLabel(segment.startMinute), 'UTC')} – ${fmt.timeIn(minuteLabel(segment.endMinute), 'UTC')}`}</span>
            </div>
          ))
        : null}
      {suggestion
        ? previewSegments(intervalOfSpan(suggestion, zone), days).map((segment) => (
            <div key={`s${segment.dayIndex}`} className="pointer-events-none absolute z-4 box-border rounded-sm border border-dashed border-primary bg-selected px-1.5 py-0.5 text-xs font-medium text-selected-foreground" style={style(segment)} aria-hidden="true">
              {fmt.timeIn(minuteLabel(segment.startMinute), 'UTC')}
            </div>
          ))
        : null}
    </>
  )
}

export function AllDayGhosts(props: Common & { lane: number | null }) {
  const ghost = useGhost(props)
  if (!ghost.interval?.allDay) return null
  const span = allDaySpan(ghost.interval, props.days)
  if (!span) return null
  const count = props.days.length
  return (
    <div data-draft className={cn(ghostClass, ENTRY_FILL[ghost.color], 'pt-0 leading-5')} style={{ top: 4 + (ghost.isLive ? 0 : (props.lane ?? 0)) * LANE_HEIGHT, left: `calc(${(span.from / count) * 100}% + 2px)`, width: `calc(${((span.to - span.from + 1) / count) * 100}% - 4px)`, height: LANE_HEIGHT - 4 }} aria-hidden="true">
      <span className="block truncate font-medium">{ghost.title}</span>
    </div>
  )
}
