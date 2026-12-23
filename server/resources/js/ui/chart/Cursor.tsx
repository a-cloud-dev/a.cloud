import { stacked as stack } from './scale'
import { markerPath } from './series'
import type { ChartKind, DrawnSeries, Frame } from './types'

type Props = { at: number; kind: ChartKind; stacked: boolean; series: readonly DrawnSeries[]; frame: Frame }

export function Cursor({ at, kind, stacked, series, frame }: Props) {
  const x = frame.xs[at] ?? 0
  if (kind === 'bar') {
    const band = frame.width / Math.max(frame.xs.length, 1)
    return <rect x={x - band / 2} y={0} width={band} height={frame.height} className="fill-foreground opacity-5" />
  }
  const layers = stacked && kind === 'area' ? stack(series.map((each) => each.values)) : null
  return (
    <>
      <line x1={x} x2={x} y1={0} y2={frame.height} className="stroke-subtle" />
      {series.map(({ id, values, look }, index) => {
        const value = values[at] ?? null
        if (value === null) return null
        const y = frame.y(layers ? (layers[index]?.[at]?.[1] ?? 0) : value)
        return <path key={id} d={markerPath(look.shape, x, y, kind === 'points' ? 6 : 4.5)} fill={look.color} className="stroke-background" strokeWidth={2} />
      })}
    </>
  )
}
