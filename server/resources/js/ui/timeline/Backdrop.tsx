import { segments, type Scale, type Unit } from './time'
import type { TimelineMarker } from './types'

const LINES: Record<Scale, Unit> = { week: 'week', month: 'month', quarter: 'month' }

type Props = { scale: Scale; from: number; first: number; last: number; dayWidth: number; today: number; markers: readonly TimelineMarker[] }

export function Backdrop({ scale, from, first, last, dayWidth, today, markers }: Props) {
  const left = (day: number) => (day - from) * dayWidth
  return (
    <div aria-hidden className="pointer-events-none absolute inset-0">
      {segments(LINES[scale], first, last).map(([start]) => (
        <div key={start} className="absolute inset-y-0 border-l border-border" style={{ left: left(start) }}>
          {scale === 'week' ? <div className="absolute inset-y-0 bg-muted/50" style={{ left: 5 * dayWidth, width: 2 * dayWidth }} /> : null}
        </div>
      ))}
      <div data-today className="absolute inset-y-0 w-0.5 bg-primary" style={{ left: left(today) + dayWidth / 2 - 1 }} />
      {markers.map((marker) => (
        <div key={`${marker.day}:${marker.label}`} className="absolute inset-y-0 border-l border-dashed border-signal-violet" style={{ left: left(marker.day + 1) }} />
      ))}
    </div>
  )
}

const WIDEST = 160
const CLOSEST = 48

function grouped(markers: readonly TimelineMarker[], dayWidth: number) {
  return markers
    .toSorted((a, b) => a.day - b.day)
    .reduce<readonly { day: number; labels: readonly string[] }[]>((groups, { day, label }) => {
      const open = groups.at(-1)
      return open && (day - open.day) * dayWidth < CLOSEST ? [...groups.slice(0, -1), { day: open.day, labels: [...open.labels, label] }] : [...groups, { day, labels: [label] }]
    }, [])
}

export function Releases({ from, dayWidth, markers }: Pick<Props, 'from' | 'dayWidth' | 'markers'>) {
  const groups = grouped(markers, dayWidth)
  return groups.map(({ day, labels }, at) => {
    const room = ((groups[at + 1]?.day ?? Infinity) - day) * dayWidth - 4
    return (
      <span
        key={day}
        data-marker
        title={labels.join(', ')}
        className="absolute top-0.5 truncate rounded-r-sm border border-signal-violet/40 bg-background px-1.5 text-xs leading-4 text-signal-violet"
        style={{ left: (day + 1 - from) * dayWidth, maxWidth: Math.min(WIDEST, room) }}
      >
        {labels.join(', ')}
      </span>
    )
  })
}
