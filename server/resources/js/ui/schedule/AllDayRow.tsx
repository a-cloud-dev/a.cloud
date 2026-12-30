import { memo, type ReactNode } from 'react'
import { useT } from '@/i18n'
import { cn } from '../cn'
import { RowButton } from '../kit/RowButton'
import type { BarSegment } from './bars'
import { useScheduleText } from './context'
import { gutterColumns } from './geometry'
import { spokenTitle } from './items'
import { AlsoBars, CheckMark, chipClass, EntryIcon } from './chip'

export const LANE_HEIGHT = 24
export const COLLAPSED_LANES = 3

type Props = {
  second: boolean
  days: readonly number[]
  names?: readonly string[]
  bars: readonly BarSegment[]
  selectedId: string | null
  expanded: boolean
  onToggle: () => void
  tabbableId: string | null
  ghostLane: number | null
  ghost: ReactNode
}

export const AllDayRow = memo(function AllDayRow({ second, days, names, bars, selectedId, expanded, onToggle, tabbableId, ghostLane, ghost }: Props) {
  const { fmt } = useScheduleText()
  const t = useT()
  const laneCount = bars.reduce((max, bar) => Math.max(max, bar.lane + 1), (ghostLane ?? -1) + 1)
  const limit = expanded ? laneCount : Math.min(laneCount, COLLAPSED_LANES)
  const rows = Math.max(1, limit + (laneCount > COLLAPSED_LANES ? 1 : 0))
  const first = days[0] ?? 0
  const count = days.length
  const hidden = days.map((day) => bars.filter((bar) => bar.lane >= limit && bar.startDay <= day && bar.endDay > day).length)
  return (
    <div className="grid border-t border-border" style={gutterColumns(second)}>
      <div className="flex items-start justify-end pt-1.5 pr-2 text-xs text-subtle" />
      <div className="relative grid" style={{ height: rows * LANE_HEIGHT + 8, gridTemplateColumns: `repeat(${count}, minmax(0, 1fr))` }} data-zone="allday" role="row">
        {days.map((day, index) => {
          const mine = bars.filter((bar) => bar.lane < limit && Math.max(bar.startDay, first) === day)
          return (
            <div key={day} role="gridcell" aria-label={`${names?.[index] ?? fmt.dayLong(day)}, ${t('plugin.calendar.allDay')}`} className="border-l border-border">
              {index === 0 ? ghost : null}
              {mine.map((bar) => {
                const { key, entry } = bar.item
                const title = entry.title || t('plugin.calendar.untitled')
                return (
                  <div
                    key={key}
                    role="button"
                    tabIndex={tabbableId === key ? 0 : -1}
                    className={cn(chipClass(bar.item, selectedId === key), 'h-5 overflow-visible px-1.5 text-xs leading-5 font-medium after:absolute after:inset-x-0 after:-inset-y-0.5', bar.continuesBefore && 'rounded-l-none', bar.continuesAfter && 'rounded-r-none')}
                    style={{ top: 4 + bar.lane * LANE_HEIGHT, left: `calc(${((bar.startDay - first) / count) * 100}% + 2px)`, width: `calc(${((bar.endDay - bar.startDay) / count) * 100}% - 4px)` }}
                    data-occ={key}
                    data-focus={key}
                    aria-label={`${spokenTitle(entry, t)}, ${t('plugin.calendar.allDay')}`}
                    title={title}
                  >
                    <span className="block truncate">
                      {entry.check ? <CheckMark check={entry.check} /> : null}
                      <EntryIcon icon={entry.icon} />
                      {title}
                    </span>
                    <AlsoBars signals={entry.also} />
                  </div>
                )
              })}
              {laneCount > COLLAPSED_LANES && ((hidden[index] ?? 0) > 0 || expanded) ? (
                <RowButton
                  onClick={onToggle}
                  aria-expanded={expanded}
                  className="absolute z-1 min-h-0 w-auto text-xs font-medium text-muted-foreground"
                  style={{ top: 4 + limit * LANE_HEIGHT, left: `calc(${(index / count) * 100}% + 4px)` }}
                >
                  {expanded ? '–' : t('plugin.calendar.more', { n: String(hidden[index] ?? 0) })}
                </RowButton>
              ) : null}
            </div>
          )
        })}
      </div>
    </div>
  )
})
