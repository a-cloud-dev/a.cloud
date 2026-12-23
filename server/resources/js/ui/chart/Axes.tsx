import { dayTicks, labelStep } from './scale'
import type { ChartAxis, Frame } from './types'

const LETTER = 6.6
const GAP = 14

type Props = { frame: Frame; x: ChartAxis; ticks: readonly number[]; banded: boolean; format: (value: number) => string }

export const gutterFor = (ticks: readonly number[], format: (value: number) => string): number => Math.ceil(Math.max(...ticks.map((tick) => format(tick).length)) * LETTER) + 14

type Label = { at: number; x: number; name: string }

function evenLabels(frame: Frame, x: ChartAxis, banded: boolean): Label[] {
  const names = x.ticks ?? x.labels
  const wide = Math.max(...names.map((name) => name.length)) * LETTER + GAP
  const [left, right] = [frame.xs[0] ?? 0, frame.xs[frame.xs.length - 1] ?? 0]
  const { days, dayName } = x
  if (!banded && days && dayName && days.length > 1) {
    const [first, last] = [Math.min(...days), Math.max(...days)]
    const [from, to] = [Math.min(...frame.xs), Math.max(...frame.xs)]
    return dayTicks(first, last, to - from, wide).map((day) => ({ at: day, x: from + ((day - first) / Math.max(last - first, 1)) * (to - from), name: dayName(day) }))
  }
  const apart = names.length > 1 ? Math.abs(right - left) / (names.length - 1) : frame.width
  const step = labelStep(1, apart, wide)
  return names.flatMap((name, at) => (at % step === 0 ? [{ at, x: frame.xs[at] ?? 0, name }] : []))
}

function XLabels({ frame, x, banded }: Pick<Props, 'frame' | 'x' | 'banded'>) {
  return evenLabels(frame, x, banded).map((label) => (
    <text key={label.at} x={label.x} y={frame.height + 18} textAnchor="middle">
      {label.name}
    </text>
  ))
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
