import type { LucideIcon } from '../Icon'
import type { Signal } from '../theme/signal'

type ScheduleClock = 'auto' | '12' | '24'

export type ScheduleView = 'day' | 'week' | 'month' | 'list' | 'year'

export type ScheduleSpan = { start: string; end: string; allDay: boolean }

type ScheduleAction = { id: string; label: string; icon: 'accept' | 'decline' }

export type ScheduleEntry = ScheduleSpan & {
  key: string
  title: string
  icon?: LucideIcon
  color: Signal
  state: 'firm' | 'tentative' | 'unanswered' | 'free'
  editable: boolean
  declined?: boolean
  also?: readonly Signal[]
  check?: 'open' | 'done'
  detail?: string
  bufferMinutes?: number
  lanes?: readonly string[]
  actions?: readonly ScheduleAction[]
}

export type ScheduleDraft = ScheduleSpan & { title: string; color: Signal }

export type ScheduleLane = {
  key: string
  name: string
  note?: string
  color: Signal
  open: ReadonlyArray<{ start: string; end: string }>
  busy: ReadonlyArray<{ start: string; end: string; tentative: boolean }>
}

export type ScheduleWorkHours = Readonly<Record<number, ReadonlyArray<readonly [number, number]>>>

type ScheduleChange = { kind: 'move' | 'resize'; copy: boolean }

export type ScheduleGridProps = {
  view: ScheduleView
  date: string
  dayCount?: number
  weekStart?: number
  hiddenWeekdays?: readonly number[]
  entries: readonly ScheduleEntry[]
  timeZone: string
  secondTimeZone?: string | null
  selectedKey?: string | null
  draft?: ScheduleDraft | null
  suggestion?: ScheduleSpan | null
  newColor?: Signal
  lanes?: readonly ScheduleLane[]
  sideBySide?: boolean
  counts?: Readonly<Record<string, number>>
  workHours?: ScheduleWorkHours
  weekNumbers?: boolean
  hourHeight?: number
  phoneDays?: number
  pager?: boolean
  onListEnd?: () => void
  clock?: ScheduleClock
  onSelect?: (key: string | null) => void
  onOpen?: (key: string) => void
  onCreate?: (span: ScheduleSpan) => void
  onChange?: (key: string, span: ScheduleSpan, change: ScheduleChange) => void
  onDelete?: (key: string) => void
  onCheck?: (key: string) => void
  onDate?: (date: string) => void
  onHourHeight?: (height: number) => void
  onOpenDay?: (date: string) => void
  onOpenMonth?: (date: string) => void
  onAction?: (key: string, action: string) => void
}
