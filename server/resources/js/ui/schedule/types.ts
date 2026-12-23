import type { Signal } from '../theme/signal'

export type ScheduleView = 'day' | 'week' | 'month' | 'list'

export type ScheduleSpan = { start: string; end: string; allDay: boolean }

export type ScheduleAction = { id: string; label: string; icon: 'accept' | 'decline' }

export type ScheduleEntry = ScheduleSpan & {
  key: string
  title: string
  color: Signal
  state: 'firm' | 'tentative' | 'free'
  editable: boolean
  declined?: boolean
  detail?: string
  bufferMinutes?: number
  actions?: readonly ScheduleAction[]
}

export type ScheduleDraft = ScheduleSpan & { title: string; color: Signal }

export type ScheduleLane = {
  key: string
  name: string
  color: Signal
  open: ReadonlyArray<{ start: string; end: string }>
  busy: ReadonlyArray<{ start: string; end: string; tentative: boolean }>
}

export type ScheduleWorkHours = { startMinute: number; endMinute: number; weekdays: readonly number[] }

export type ScheduleAnchor = { x: number; y: number; side?: 'left' | 'right' | 'bottom' }

export type ScheduleChange = { kind: 'move' | 'resize'; copy: boolean }

export type ScheduleLabels = {
  grid: string
  cell: string
  week: string
  allDay: string
  more: string
  untitled: string
  list: string
  empty: string
  emptyDay: string
  clocksForward: string
  clocksBack: string
  shortDay: string
  longDay: string
  earlier: string
  later: string
}

export type ScheduleGridProps = {
  view: ScheduleView
  date: string
  dayCount?: number
  weekStart?: number
  hiddenWeekdays?: readonly number[]
  entries: readonly ScheduleEntry[]
  timeZone: string
  secondTimeZone?: string | null
  locale: string
  labels: ScheduleLabels
  selectedKey?: string | null
  draft?: ScheduleDraft | null
  suggestion?: ScheduleSpan | null
  newColor?: Signal
  lanes?: readonly ScheduleLane[]
  workHours?: ScheduleWorkHours
  weekNumbers?: boolean
  hourHeight?: number
  onSelect?: (key: string | null) => void
  onOpen?: (key: string, at: ScheduleAnchor) => void
  onCreate?: (span: ScheduleSpan, at: ScheduleAnchor) => void
  onChange?: (key: string, span: ScheduleSpan, change: ScheduleChange) => void
  onDelete?: (key: string) => void
  onDate?: (date: string) => void
  onOpenDay?: (date: string) => void
  onAction?: (key: string, action: string) => void
}
