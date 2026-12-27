import { memo } from 'react'
import { useT } from '@/i18n'
import { useScheduleText } from './context'
import { isoWeekday, zoneTable } from './time'
import { dayShape, wallMinute } from './day'
import type { DayLayout } from './dayLayout'
import type { ScheduleLane, ScheduleWorkHours } from './types'
import type { MachineStore } from './machineStore'
import { SIGNAL_BG } from '../theme/signal'
import { cn } from '../cn'
import { EntryBlock } from './EntryBlock'
import { LANE_PX, MIN_BLOCK_PX, MINUTES_PER_DAY } from './geometry'
import type { MoreAsked } from './MorePopover'
import { RowButton } from '../kit/RowButton'

type Props = {
  days: readonly number[]
  layouts: readonly DayLayout[]
  hourHeight: number
  dayWidth: number
  selectedId: string | null
  tabbableId: string | null
  store: MachineStore
  lanes: readonly ScheduleLane[]
  workHours: ScheduleWorkHours
  onMore: (asked: MoreAsked) => void
}

type LaneSegments = { open: Array<[number, number]>; busy: Array<{ from: number; to: number; tentative: boolean }> }

function laneSegments(lane: ScheduleLane, zone: string, day: number): LaneSegments {
  const shape = dayShape(zone, day)
  const table = zoneTable(zone)
  const clip = (span: { start: string; end: string }): [number, number] | null => {
    const start = Date.parse(span.start)
    const end = Date.parse(span.end)
    if (!(start < shape.endMs && end > shape.startMs)) return null
    return [wallMinute(table, day, Math.max(start, shape.startMs)), end >= shape.endMs ? MINUTES_PER_DAY : wallMinute(table, day, end)]
  }
  return {
    open: lane.open.map(clip).filter((range) => range !== null),
    busy: lane.busy.flatMap((span) => {
      const range = clip(span)
      return range ? [{ from: range[0], to: range[1], tentative: span.tentative }] : []
    }),
  }
}

export const DayColumns = memo(function DayColumns(props: Props) {
  const { fmt, zone } = useScheduleText()
  const t = useT()
  const { days, layouts, hourHeight, workHours } = props
  const count = days.length
  const lanePad = props.lanes.length > 0 ? props.lanes.length * LANE_PX + 2 : 0
  const px = (minutes: number) => (minutes / 60) * hourHeight
  return (
    <>
      {layouts.map((layout, index) => {
        const day = layout.day
        const weekday = isoWeekday(day)
        const weekend = !workHours.weekdays.includes(weekday)
        const shape = dayShape(zone, day)
        const cellStyle = { left: `${(index / count) * 100}%`, width: `${100 / count}%` }
        return (
          <div
            key={day}
            role="gridcell"
            className={cn('absolute inset-y-0 border-l border-border outline-none', weekend && 'bg-sidebar')}
            style={cellStyle}
            data-day={day}
            aria-label={t('plugin.calendar.cell', { day: fmt.dayLong(day), count: String(layout.blocks.length) })}
          >
            {weekend ? null : (
              <>
                <div className="pointer-events-none absolute inset-x-0 bg-sidebar" style={{ top: 0, height: px(workHours.startMinute) }} />
                <div className="pointer-events-none absolute inset-x-0 bottom-0 bg-sidebar" style={{ top: px(workHours.endMinute) }} />
              </>
            )}
            {shape.irregular ? (
              <div
                className={cn('pointer-events-none absolute inset-x-0 border-y border-dashed border-input', shape.irregular.kind === 'fold' ? 'bg-selected' : 'bg-accent')}
                style={{ top: px(shape.irregular.fromMinute), height: px(shape.irregular.toMinute - shape.irregular.fromMinute) }}
                title={shape.irregular.kind === 'gap' ? t('plugin.calendar.clocksForward') : t('plugin.calendar.clocksBack')}
              />
            ) : null}
            {props.lanes.length > 0 ? (
              <div className="pointer-events-none absolute inset-y-0 left-0" style={{ width: lanePad }}>
                {props.lanes.map((lane, laneIndex) => {
                  const segments = laneSegments(lane, zone, day)
                  return (
                    <div key={lane.key} className="absolute inset-y-0 w-1 overflow-hidden rounded-sm bg-accent" style={{ left: laneIndex * LANE_PX + 1 }} title={lane.name}>
                      {segments.open.map(([from, to], openIndex) => (
                        <div key={openIndex} className="absolute inset-x-0 bg-background" style={{ top: px(from), height: px(to - from) }} />
                      ))}
                      {segments.busy.map((item, busyIndex) => (
                        <div key={busyIndex} className={cn('absolute inset-x-0', SIGNAL_BG[lane.color], item.tentative && 'opacity-50')} style={{ top: px(item.from), height: Math.max(2, px(item.to - item.from)) }} />
                      ))}
                    </div>
                  )
                })}
              </div>
            ) : null}
            <div className="absolute inset-y-0 right-0 isolate" style={{ left: lanePad }} data-zone="timed">
              {layout.blocks.map((block) => (
                <EntryBlock
                  key={`${block.item.key}@${block.day}`}
                  block={block}
                  hourHeight={hourHeight}
                  columnPx={(props.dayWidth - lanePad) * block.width}
                  tabbable={props.tabbableId === block.item.key && !block.continuesBefore}
                  selected={props.selectedId === block.item.key}
                  store={props.store}
                />
              ))}
              {layout.rests.map((rest) => (
                <RowButton
                  key={rest.startMinute}
                  className="absolute box-border min-h-0 justify-center overflow-hidden bg-muted px-0 text-xs font-medium text-muted-foreground ring-1 ring-background"
                  style={{ top: px(rest.startMinute), height: Math.max(MIN_BLOCK_PX, px(rest.endMinute - rest.startMinute) - 1), left: `${rest.left * 100}%`, width: `calc(${rest.width * 100}% - 3px)` }}
                  aria-haspopup="dialog"
                  aria-label={t('plugin.calendar.more', { n: String(rest.items.length) })}
                  onClick={(event) => props.onMore({ day, items: rest.items, target: event.currentTarget })}
                >
                  {`+${rest.items.length}`}
                </RowButton>
              ))}
            </div>
          </div>
        )
      })}
    </>
  )
})
