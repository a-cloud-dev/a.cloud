import { Key } from './Key'
import { titleOf, type ChartAxis, type ChartKind, type ChartTarget, type DrawnSeries } from './types'

type Props = { at: number; left: number; flipped: boolean; x: ChartAxis; kind: ChartKind; series: readonly DrawnSeries[]; target?: ChartTarget; format: (value: number) => string; chosen?: string }

export function Tip({ at, left, flipped, x, kind, series, target, format, chosen }: Props) {
  const goal = target?.values[at] ?? null
  return (
    <div
      data-slot="chart-tip"
      aria-hidden
      className="pointer-events-none absolute top-1 z-10 grid w-max max-w-56 gap-1 rounded-md border border-border bg-popover px-2.5 py-2 text-xs text-popover-foreground shadow-md"
      style={flipped ? { right: `calc(100% - ${left - 12}px)` } : { left: left + 12 }}
    >
      <span className="font-medium">{titleOf(x, at)}</span>
      {series.map(({ id, label, values, look }) => {
        const value = values[at] ?? null
        return value === null ? null : (
          <span key={id} data-chosen={id === chosen ? true : undefined} className="flex items-center gap-1.5 rounded-sm data-chosen:bg-accent">
            <Key kind={kind} look={look} />
            <span className="min-w-0 truncate text-muted-foreground">{label}</span>
            <span className="ml-auto pl-3 font-medium tabular-nums">{format(value)}</span>
          </span>
        )
      })}
      {target && goal !== null ? (
        <span className="flex items-center gap-1.5">
          <Key kind="target" />
          <span className="min-w-0 truncate text-muted-foreground">{target.label}</span>
          <span className="ml-auto pl-3 font-medium tabular-nums">{format(goal)}</span>
        </span>
      ) : null}
    </div>
  )
}
