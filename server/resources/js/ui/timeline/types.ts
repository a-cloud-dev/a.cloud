import type { Signal } from '../theme/signal'
import type { Reorder } from './reorder'
import type { Edge, Scale, Span } from './time'

export const ROW = 36
export const HEAD = 56
export const MARKER_LINE = 24

export const headOf = (markers: readonly unknown[]): number => (markers.length > 0 ? HEAD + MARKER_LINE : HEAD)

export type TimelineRow = { id: string; parent?: string; title: string; start?: number; end?: number; signal?: Signal; progress?: number; folded?: boolean }

export type TimelineLink = { source: string; target: string }

export type TimelineMarker = { day: number; label: string }

export type TimelineTexts = {
  help: string
  today: string
  fold: (title: string) => string
  unfold: (title: string) => string
  draw: (title: string) => string
  show: (title: string) => string
  linking: (from: string, to: string) => string
  unlink: (from: string, to: string) => string
  moved: (title: string) => string
  scale: string
  week: string
  month: string
  quarter: string
}

export type TimelineFormat = {
  day: (day: number) => string
  dayOfMonth: (day: number) => string
  month: (day: number) => string
  monthName: (day: number) => string
  quarter: (day: number) => string
  quarterName: (day: number) => string
  year: (day: number) => string
  percent: (share: number) => string
}

export type TimelineProps = {
  label: string
  column: string
  scale: Scale
  today: number
  rows: readonly TimelineRow[]
  links?: readonly TimelineLink[]
  markers?: readonly TimelineMarker[]
  empty?: string
  format: TimelineFormat
  texts: TimelineTexts
  onMove?: (id: string, span: Span) => void
  onOpen?: (id: string) => void
  onLink?: (from: string, to: string) => void
  onUnlink?: (from: string, to: string) => void
  onReorder?: (move: Reorder) => void
  onScale?: (scale: Scale) => void
}

export type Drag = Edge | 'link' | 'draw'

export type Draft = { id: string; span: Span; drawing?: boolean }

export type Linking = { from: string; to: string; x?: number; y?: number }

export const spanOf = ({ start, end }: TimelineRow): Span | null => {
  const from = start ?? end
  const to = end ?? start
  return from === undefined || to === undefined ? null : { start: Math.min(from, to), end: Math.max(from, to) }
}

export const rangeText = (format: TimelineFormat, { start, end }: Span): string => (start === end ? format.day(start) : `${format.day(start)} – ${format.day(end)}`)
