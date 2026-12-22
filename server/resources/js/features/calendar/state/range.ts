import { monthWeekStarts, timeGridDays } from '@/ui/schedule/range'
import { addMonthsToDay, dayNumberOf, dayOfYmd, ymdOfDay } from '../engine/time'

export type ViewKind = 'day' | '4days' | 'week' | 'workweek' | 'month' | 'year' | 'agenda'

export const GRID_VIEWS: readonly ViewKind[] = ['day', '4days', 'week', 'workweek']
export const VIEW_ORDER: readonly ViewKind[] = ['day', '4days', 'week', 'workweek', 'month', 'year', 'agenda']

export function isGridView(view: ViewKind): boolean {
  return GRID_VIEWS.includes(view)
}

const WEEKEND: readonly number[] = [6, 7]

export function hiddenWeekdays(view: ViewKind, showWeekends: boolean): readonly number[] {
  return view === 'workweek' || !showWeekends ? WEEKEND : []
}

export function gridDays(view: ViewKind, anchor: number, weekStart: number, showWeekends = true): number[] {
  const hidden = hiddenWeekdays(view, showWeekends)
  if (view === 'day' || view === '4days') return timeGridDays('day', anchor, view === 'day' ? 1 : 4, weekStart, hidden)
  return timeGridDays('week', anchor, 7, view === 'workweek' ? 1 : weekStart, hidden)
}

export function visibleRange(view: ViewKind, anchor: number, weekStart: number): { fromDay: number; toDay: number } {
  if (view === 'month') {
    const weeks = monthWeekStarts(anchor, weekStart)
    const first = weeks[0] ?? anchor
    return { fromDay: first, toDay: first + weeks.length * 7 }
  }
  if (view === 'year') {
    const year = ymdOfDay(anchor).year
    return { fromDay: dayOfYmd(year, 1, 1), toDay: dayOfYmd(year + 1, 1, 1) }
  }
  if (view === 'agenda') return { fromDay: anchor, toDay: anchor + 14 }
  const days = gridDays(view, anchor, weekStart)
  return { fromDay: days[0] ?? anchor, toDay: (days[days.length - 1] ?? anchor) + 1 }
}

export function stepAnchor(view: ViewKind, anchor: number, direction: 1 | -1): number {
  switch (view) {
    case 'day':
      return anchor + direction
    case '4days':
      return anchor + 4 * direction
    case 'week':
    case 'workweek':
      return anchor + 7 * direction
    case 'agenda':
      return anchor + 14 * direction
    case 'month':
      return addMonthsToDay(anchor, direction)
    case 'year':
      return addMonthsToDay(anchor, 12 * direction)
  }
}

export function todayOf(nowMs: number, zoneOffset: number): number {
  return dayNumberOf(nowMs + zoneOffset)
}
