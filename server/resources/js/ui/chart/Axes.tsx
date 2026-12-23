import { labelStep } from './scale'
import type { ChartAxis, Frame } from './types'

const LETTER = 6.6
const GAP = 14

type Props = { frame: Frame; x: ChartAxis; ticks: readonly number[]; banded: boolean; format: (value: number) => string }

export const gutterFor = (ticks: readonly number[], format: (value: number) => string): number => Math.ceil(Math.max(...ticks.map((tick) => format(tick).length)) * LETTER) + 14

function XLabels({ frame, x, banded }: Pick<Props, 'frame' | 'x' | 'banded'>) {
  const names = x.ticks ?? x.labels
  const wide = Math.max(...names.map((name) => name.length)) * LETTER + GAP
  const apart = frame.xs.length > 1 ? Math.abs((frame.xs[frame.xs.length - 1] ?? 0) - (frame.xs[0] ?? 0)) / (frame.xs.length - 1) : frame.width
  const step = labelStep(1, apart, wide)
  let edge = -Infinity
  return names.map((name, at) => {
    const middle = frame.xs[at] ?? 0
    const half = (name.length * LETTER) / 2
    const anchor = !banded && middle - half < 0 ? 'start' : !banded && middle + half > frame.width ? 'end' : 'middle'
    const start = anchor === 'start' ? middle : anchor === 'end' ? middle - 2 * half : middle - half
    if (at % step !== 0 || start < edge + GAP - 4) return null
    edge = start + 2 * half
    return (
      <text key={at} x={middle} y={frame.height + 18} textAnchor={anchor}>
        {name}
      </text>
    )
  })
}

export function Axes({ frame, x, ticks, banded, format }: Props) {
  return (
    <g className="fill-subtle text-xs tabular-nums">
      {ticks.map((tick) => (
        <g key={tick}>
          <line x1={0} x2={frame.width} y1={frame.y(tick)} y2={frame.y(tick)} className="stroke-border" strokeDasharray={tick === 0 ? undefined : '2 3'} />
          <text x={-8} y={frame.y(tick)} dy="0.32em" textAnchor="end">
            {format(tick)}
          </text>
        </g>
      ))}
      <XLabels frame={frame} x={x} banded={banded} />
    </g>
  )
}
