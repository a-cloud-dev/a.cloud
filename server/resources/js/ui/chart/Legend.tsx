import { cn } from '../shadcn/utils'
import { Key } from './Key'
import type { ChartKind, ChartLevel, ChartTarget, DrawnSeries } from './types'

type Props = { kind: ChartKind; series: readonly DrawnSeries[]; hidden: ReadonlySet<string>; toggle: (id: string) => void; target?: ChartTarget; average?: ChartLevel }

const ENTRY = 'inline-flex min-h-7 pointer-coarse:min-h-11 items-center gap-1.5 rounded-md px-1.5 text-xs'

export function Legend({ kind, series, hidden, toggle, target, average }: Props) {
  return (
    <div data-slot="chart-legend" className="flex flex-wrap items-center gap-x-1 text-muted-foreground">
      {series.map(({ id, label, look }) => (
        <button
          key={id}
          type="button"
          aria-pressed={!hidden.has(id)}
          onClick={() => toggle(id)}
          className={cn(ENTRY, 'cursor-pointer outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/60', hidden.has(id) && 'text-subtle line-through')}
        >
          <span className={cn('flex', hidden.has(id) && 'opacity-30 grayscale')}>
            <Key kind={kind} look={look} />
          </span>
          {label}
        </button>
      ))}
      {target ? (
        <span className={ENTRY}>
          <Key kind="target" />
          {target.label}
        </span>
      ) : null}
      {average ? (
        <span className={ENTRY}>
          <Key kind="average" />
          {average.label}
        </span>
      ) : null}
    </div>
  )
}
