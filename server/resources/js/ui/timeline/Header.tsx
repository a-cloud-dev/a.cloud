import { useT } from '@/i18n'
import { Button } from '../Button'
import { Releases } from './Backdrop'
import { segments, type Scale, type Unit } from './time'
import { HEAD, headOf, MARKER_LINE, type TimelineFormat, type TimelineMarker } from './types'

const TIERS: Record<Scale, readonly [Unit, Unit]> = { week: ['month', 'day'], month: ['quarter', 'month'], quarter: ['year', 'quarter'] }

const NAMES: Record<Scale, readonly [keyof TimelineFormat, keyof TimelineFormat]> = {
  week: ['month', 'dayOfMonth'],
  month: ['quarter', 'monthName'],
  quarter: ['year', 'quarterName'],
}

type Window = { from: number; first: number; last: number; width: number }

type Props = { column: string; columnWidth: number; scale: Scale; window: Window; dayWidth: number; today: number; format: TimelineFormat; onToday: () => void; markers: readonly TimelineMarker[] }

function Tier({ unit, name, window, dayWidth, today, format, lower = false }: { unit: Unit; name: keyof TimelineFormat; window: Window; dayWidth: number; today: number; format: TimelineFormat; lower?: boolean }) {
  return segments(unit, window.first, window.last).map(([start, end]) => {
    const current = lower && today >= start && today < end
    return (
      <div
        key={start}
        className={!lower ? 'absolute top-0 h-7 border-l border-border' : 'absolute top-7 flex h-7 justify-center'}
        style={{ left: (start - window.from) * dayWidth, width: (end - start) * dayWidth }}
      >
        <span
          className={!lower ? 'sticky inline-block px-2 text-xs leading-7 font-medium whitespace-nowrap text-foreground' : current ? 'my-1 flex min-w-5 items-center justify-center rounded-full bg-primary px-1 text-xs whitespace-nowrap text-primary-foreground' : 'text-xs leading-7 whitespace-nowrap text-subtle tabular-nums'}
          style={lower ? undefined : { left: 'var(--timeline-column)' }}
        >
          {format[name](start)}
        </span>
      </div>
    )
  })
}

export function Header({ column, columnWidth, scale, window, dayWidth, today, format, onToday, markers }: Props) {
  const t = useT()
  const [upper, lower] = TIERS[scale]
  const [upperName, lowerName] = NAMES[scale]
  return (
    <div className="sticky top-0 z-30 flex border-b border-border bg-background" style={{ height: headOf(markers), width: columnWidth + window.width }}>
      <div className="sticky left-0 z-10 flex shrink-0 items-end justify-between gap-1 border-r border-border bg-background px-2 pb-0.5" style={{ width: columnWidth }}>
        <div className="flex h-control min-w-0 flex-1 items-center justify-between gap-1">
          <span className="min-w-0 truncate text-xs font-medium text-muted-foreground">{column}</span>
          <Button variant="text" compact onClick={onToday}>
            {t('plugin.timeline.today')}
          </Button>
        </div>
      </div>
      <div className="relative" style={{ width: window.width }}>
        {markers.length > 0 ? (
          <div data-slot="timeline-markers" className="absolute inset-x-0 border-t border-border" style={{ top: HEAD, height: MARKER_LINE }}>
            <Releases from={window.from} dayWidth={dayWidth} markers={markers} />
          </div>
        ) : null}
        <div aria-hidden>
        <Tier unit={upper} name={upperName} window={window} dayWidth={dayWidth} today={today} format={format} />
        <Tier unit={lower} name={lowerName} window={window} dayWidth={dayWidth} today={today} format={format} lower />
        </div>
      </div>
    </div>
  )
}
