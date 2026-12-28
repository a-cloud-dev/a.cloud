import { alone, areaPath, barPath, linePath } from './paths'
import { stacked as stack, type Span } from './scale'
import { markerPath } from './series'
import type { ChartKind, DrawnSeries, Frame } from './types'

const BAR_WIDEST = 24
const STACK_WIDEST = 32
const BAR_GAP = 2

function Alone({ values, color, frame }: { values: DrawnSeries['values']; color: string; frame: Frame }) {
  return alone(values, frame).map((at) => <circle key={at} data-alone cx={frame.xs[at]} cy={frame.y(values[at] ?? 0)} r={3} fill={color} />)
}

type Props = { kind: ChartKind; stacked: boolean; step?: boolean; series: readonly DrawnSeries[]; frame: Frame }

function Lines({ series, frame, step }: Pick<Props, 'series' | 'frame' | 'step'>) {
  return series.map(({ id, values, look }) => (
    <g key={id} data-series={id}>
      <path d={linePath(values, frame, step)} fill="none" stroke={look.color} strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" strokeDasharray={look.dash} />
      <Alone values={values} color={look.color} frame={frame} />
    </g>
  ))
}

function Areas({ series, frame, stacked, step }: Pick<Props, 'series' | 'frame' | 'stacked' | 'step'>) {
  const layers = stacked ? stack(series.map((each) => each.values)) : series.map((each) => stack([each.values])[0] ?? [])
  return series.map(({ id, look }, at) => {
    const spans: Span[] = (layers[at] ?? []).slice(0, frame.xs.length)
    return (
      <g key={id} data-series={id}>
        <path d={areaPath(spans, frame, step)} fill={look.color} fillOpacity={stacked ? 0.3 : 0.12} />
        <path d={linePath(spans.map((span) => span[1]), frame, step)} fill="none" stroke={look.color} strokeWidth={2} strokeLinejoin="round" strokeDasharray={look.dash} />
        <Alone values={spans.map((span) => span[1])} color={look.color} frame={frame} />
      </g>
    )
  })
}

function Bars({ series, frame, stacked }: Pick<Props, 'series' | 'frame' | 'stacked'>) {
  const layers = stacked ? stack(series.map((each) => each.values)) : []
  const band = frame.width / Math.max(frame.xs.length, 1)
  const slots = stacked ? 1 : Math.max(series.length, 1)
  const width = Math.max(1, Math.min(stacked ? STACK_WIDEST : BAR_WIDEST, (band * 0.7) / slots - (slots > 1 ? BAR_GAP : 0)))
  const gap = band > 6 * slots ? BAR_GAP : 0
  const group = slots * width + (slots - 1) * gap
  const top = (at: number) => layers.reduce((found, layer, index) => ((layer[at]?.[1] ?? 0) > (layer[at]?.[0] ?? 0) ? index : found), -1)
  return series.map(({ id, values, look }, index) => (
    <g key={id} data-series={id} fill={look.color}>
      {frame.xs.map((middle, at) => {
        const value = values[at] ?? null
        if (value === null || value === 0) return null
        const [from, to] = stacked ? (layers[index]?.[at] ?? [0, 0]) : [0, value]
        const lifted = stacked && from !== 0 && Math.abs(frame.y(from) - frame.y(to)) > BAR_GAP
        const base = frame.y(from) - (lifted ? Math.sign(value) * BAR_GAP : 0)
        const left = middle - group / 2 + (stacked ? 0 : index * (width + gap))
        return <path key={at} data-at={at} d={barPath(left, width, base, frame.y(to), !stacked || top(at) === index ? 3 : 0)} />
      })}
    </g>
  ))
}

function Points({ series, frame }: Pick<Props, 'series' | 'frame'>) {
  return series.map(({ id, values, look }) => (
    <g key={id} data-series={id} fill={look.color} className="stroke-background" strokeWidth={1.5}>
      {frame.xs.map((x, at) => {
        const value = values[at] ?? null
        return value === null ? null : <path key={at} data-point data-at={at} d={markerPath(look.shape, x, frame.y(value), 4)} />
      })}
    </g>
  ))
}

export function Marks({ kind, stacked, step, series, frame }: Props) {
  switch (kind) {
    case 'line':
      return <Lines series={series} frame={frame} step={step} />
    case 'area':
      return <Areas series={series} frame={frame} stacked={stacked} step={step} />
    case 'bar':
      return <Bars series={series} frame={frame} stacked={stacked} />
    case 'points':
      return <Points series={series} frame={frame} />
    case 'ring':
      return null
  }
}
