import { cn } from '../shadcn/utils'
import { ENTRY_GROUND, ENTRY_STROKE } from '../theme/entryFill'
import { lookOf } from './series'
import type { ChartProps } from './types'

const SIZE = 180
const WIDTH = 24
const RADIUS = (SIZE - WIDTH) / 2
const AROUND = 2 * Math.PI * RADIUS
const GAP = 2
const ROW = 'flex min-h-8 pointer-coarse:min-h-11 w-full items-center gap-2 rounded-md px-2 text-left text-sm'

export function Ring({ label, x, series, format, whole: middle, onPress }: ChartProps) {
  const [whole] = series
  if (!whole) return null
  const values = x.labels.map((_, at) => Math.max(whole.values[at] ?? 0, 0))
  const total = values.reduce((sum, value) => sum + value, 0)
  const signals = x.labels.map((_, at) => lookOf(at, x.signals?.[at]).signal)
  const before = values.map((_, at) => values.slice(0, at).reduce((sum, value) => sum + value, 0))
  const several = values.filter((value) => value > 0).length > 1
  const press = onPress ? (at: number) => () => onPress({ series: whole.id, at }) : undefined

  return (
    <div className="flex flex-wrap items-center justify-center gap-4">
      <svg data-slot="chart-ring" aria-hidden width={SIZE} height={SIZE} viewBox={`0 0 ${SIZE} ${SIZE}`} className="shrink-0">
        <g transform={`rotate(-90 ${SIZE / 2} ${SIZE / 2})`} fill="none" strokeWidth={WIDTH}>
          {values.map((value, at) => {
            if (value === 0) return null
            const length = (value / total) * AROUND
            const drawn = Math.max(length - (several ? GAP : 0), 1)
            return (
              <circle key={at} data-at={at} cx={SIZE / 2} cy={SIZE / 2} r={RADIUS} strokeDasharray={`${drawn} ${AROUND - drawn}`} strokeDashoffset={-((before[at] ?? 0) / total) * AROUND} className={cn(ENTRY_STROKE[signals[at] ?? 'gray'], press && 'cursor-pointer hover:opacity-80')} onClick={press?.(at)} />
            )
          })}
        </g>
        <text x="50%" y="46%" textAnchor="middle" className="fill-foreground text-2xl font-semibold tabular-nums">
          {middle?.text ?? format(total)}
        </text>
        <text x="50%" y="60%" textAnchor="middle" className="fill-muted-foreground text-xs">
          {middle?.label ?? whole.label}
        </text>
      </svg>
      <ul data-slot="chart-parts" aria-label={label} className="m-0 min-w-48 max-w-sm flex-1 list-none p-0">
        {x.labels.map((name, at) => {
          const row = (
            <>
              <span aria-hidden className={cn('size-2.5 shrink-0 rounded-full', ENTRY_GROUND[signals[at] ?? 'gray'])} />
              <span className="min-w-0 flex-1 truncate">{name}</span>
              <span className="font-medium tabular-nums">{x.notes?.[at] ?? format(values[at] ?? 0)}</span>
              <span className="w-10 text-right text-xs text-muted-foreground tabular-nums">{Math.round(((values[at] ?? 0) / total) * 100)}%</span>
            </>
          )
          return (
            <li key={at}>
              {press ? (
                <button type="button" onClick={press(at)} className={cn(ROW, 'cursor-pointer outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/60')}>
                  {row}
                </button>
              ) : (
                <div className={ROW}>{row}</div>
              )}
            </li>
          )
        })}
      </ul>
    </div>
  )
}
