import type { Signal } from '../theme/signal'
import type { Values } from './scale'
import type { Look } from './series'

export type ChartKind = 'line' | 'bar' | 'area' | 'points' | 'ring'

type ChartSeries = { id: string; label: string; signal?: Signal; values: Values }

export type ChartAxis = { title: string; labels: readonly string[]; ticks?: readonly string[]; days?: readonly number[]; dayName?: (day: number) => string; notes?: readonly string[]; signals?: readonly Signal[] }

export type ChartTarget = { label: string; values: Values }

export type ChartLevel = { label: string; value: number }

export type ChartProps = {
  label: string
  kind: ChartKind
  stacked?: boolean
  curve?: 'step'
  x: ChartAxis
  series: readonly ChartSeries[]
  target?: ChartTarget
  average?: ChartLevel
  empty?: string
  whole?: { label: string; text: string }
  format: (value: number) => string
  onPress?: (press: { series: string; at: number }) => void
}

export type DrawnSeries = ChartSeries & { look: Look }

export type Frame = { width: number; height: number; xs: readonly number[]; y: (value: number) => number }

export const titleOf = ({ labels, notes }: ChartAxis, at: number): string => [labels[at], notes?.[at]].filter(Boolean).join(' · ')
