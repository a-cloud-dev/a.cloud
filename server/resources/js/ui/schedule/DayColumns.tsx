import { memo } from 'react'
import { useT } from '@/i18n'
import { useScheduleText } from './context'
import { isoWeekday } from './time'
import { dayShape } from './day'
import type { DayLayout } from './dayLayout'
import type { ScheduleLane, ScheduleWorkHours } from './types'
import type { MachineStore } from './machineStore'
import { SIGNAL_BG } from '../theme/signal'
import { cn } from '../cn'
import { EntryBlock } from './EntryBlock'
import { RestButton } from './RestButton'
import { LANE_PX, MIN_BLOCK_PX } from './geometry'
import { laneSegments, untold } from './lanes'
import type { MoreAsked } from './MorePopover'

type Props = {
  days: readonly number[]
  layouts: readonly DayLayout[]
  hourHeight: number
  dayWidth: number
  selectedId: string | null
  tabbableId: string | null
  store: MachineStore
  lanes: readonly ScheduleLane[]
  sideBySide: boolean
  workHours: ScheduleWorkHours
  onMore: (asked: MoreAsked) => void
}

export const DayColumns = memo(function DayColumns(props: Props) {
  const { fmt, zone } = useScheduleText()
  const t = useT()
  const { days, layouts, hourHeight, workHours } = props
  const count = days.length
  const strips = props.sideBySide ? [] : props.lanes
  const lanePad = strips.length > 0 ? strips.length * LANE_PX + 2 : 0
  const px = (minutes: number) => (minutes / 60) * hourHeight
  return (
    <>
      {layouts.map((layout, index) => {
        const day = layout.day
        const person = props.sideBySide ? props.lanes[index] : undefined
        const own = person && laneSegments(person, zone, day)
        const open = own?.open ?? workHours[isoWeekday(day)] ?? []
        const shape = dayShape(zone, day)
        const cellStyle = { left: `${(index / count) * 100}%`, width: `${100 / count}%` }
        return (
          <div
            key={person?.key ?? day}
            role="gridcell"
            className="absolute inset-y-0 border-l border-border bg-sidebar outline-none"
            style={cellStyle}
            data-day={day}
          >
            {open.map(([from, to]) => <div key={from} data-slot="work-hours" className="pointer-events-none absolute inset-x-0 bg-background" style={{ top: px(from), height: px(to - from) }} />)}
            {shape.irregular ? (
              <div
                className={cn('pointer-events-none absolute inset-x-0 border-y border-dashed border-input', shape.irregular.kind === 'fold' ? 'bg-selected' : 'bg-accent')}
                style={{ top: px(shape.irregular.fromMinute), height: px(shape.irregular.toMinute - shape.irregular.fromMinute) }}
                title={shape.irregular.kind === 'gap' ? t('plugin.calendar.clocksForward') : t('plugin.calendar.clocksBack')}
              />
            ) : null}
            {own ? untold(own.busy, layout).map((busy) => (
              <div key={busy.from} data-slot="busy" className={cn('pointer-events-none absolute inset-x-0.5 truncate rounded-sm border border-border bg-muted px-1.5 text-xs text-muted-foreground', busy.tentative && 'border-dashed')} style={{ top: px(busy.from), height: Math.max(MIN_BLOCK_PX, px(busy.to - busy.from) - 1) }}>
                {t(busy.tentative ? 'plugin.calendar.maybeBusy' : 'plugin.calendar.busy')}
              </div>
            )) : null}
            {strips.length > 0 ? (
              <div className="pointer-events-none absolute inset-y-0 left-0" style={{ width: lanePad }}>
                {strips.map((lane, laneIndex) => {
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
            <div role="group" aria-label={t.plural('plugin.calendar.cell', layout.blocks.length, { day: person?.name ?? fmt.dayLong(day) })} className="absolute inset-y-0 right-0 isolate" style={{ left: lanePad }} data-zone="timed">
              {[...layout.blocks, ...layout.rests]
                .sort((one, other) => one.startMinute - other.startMinute)
                .map((shown) =>
                  'items' in shown ? (
                    <RestButton key={`+${shown.startMinute}@${shown.left}`} day={day} rest={shown} hourHeight={hourHeight} onMore={props.onMore} />
                  ) : (
                    <EntryBlock
                      key={`${shown.item.key}@${shown.day}`}
                      block={shown}
                      hourHeight={hourHeight}
                      columnPx={(props.dayWidth - lanePad) * shown.width}
                      tabbable={props.tabbableId === shown.item.key && !shown.continuesBefore}
                      selected={props.selectedId === shown.item.key}
                      store={props.store}
                    />
                  ),
                )}
            </div>
          </div>
        )
      })}
    </>
  )
})
