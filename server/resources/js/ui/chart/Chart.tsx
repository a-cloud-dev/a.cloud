import { useRef, useState } from 'react'
import { Empty } from '../Empty'
import { useElementSize } from '../hooks/useElementSize'
import { ChartTable } from './ChartTable'
import { Legend } from './Legend'
import { Plot, PLOT_HEIGHT } from './Plot'
import { Ring } from './Ring'
import { lookOf } from './series'
import type { ChartProps } from './types'

export function Chart(props: ChartProps) {
  const { label, kind, x, series, target, average, empty } = props
  const holder = useRef<HTMLDivElement>(null)
  const { width } = useElementSize(holder)
  const [hidden, setHidden] = useState<ReadonlySet<string>>(new Set<string>())
  const nothing = x.labels.length === 0 || !series.some((each) => each.values.some((value) => (kind === 'ring' ? (value ?? 0) > 0 : value !== null)))
  const drawn = series.map((each, at) => ({ ...each, look: lookOf(at, each.signal) }))
  const toggle = (id: string) => setHidden(new Set(hidden.has(id) ? [...hidden].filter((each) => each !== id) : [...hidden, id]))

  return (
    <div ref={holder} data-slot="chart" className="grid w-full min-w-0 grid-cols-[minmax(0,1fr)] gap-1">
      {nothing ? (
        <Empty layout="note" title={empty ?? label} />
      ) : kind === 'ring' ? (
        <Ring {...props} />
      ) : (
        <>
          {series.length > 1 || target || average ? <Legend kind={kind} series={drawn} hidden={hidden} toggle={toggle} target={target} average={average} /> : null}
          <div style={{ minHeight: PLOT_HEIGHT }} className="min-w-0">
            {width > 0 ? <Plot {...props} width={width} shown={drawn.filter((each) => !hidden.has(each.id))} /> : null}
          </div>
          <ChartTable {...props} />
        </>
      )}
    </div>
  )
}
