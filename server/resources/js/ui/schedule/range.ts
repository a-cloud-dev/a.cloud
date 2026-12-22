import { addMonthsToDay, isoWeekday, monthStartDay, startOfWeekDay } from './time'

export function weekdayShown(day: number, hidden: readonly number[]): boolean {
  return !hidden.includes(isoWeekday(day))
}

export function daysFrom(first: number, count: number): number[] {
  return Array.from({ length: count }, (_, index) => first + index)
}

export function timeGridDays(view: 'day' | 'week', anchor: number, dayCount: number, weekStart: number, hidden: readonly number[]): number[] {
  const all = view === 'day' ? daysFrom(anchor, dayCount) : daysFrom(startOfWeekDay(anchor, weekStart), 7)
  const shown = all.filter((day) => weekdayShown(day, hidden))
  return shown.length > 0 ? shown : all
}

export function monthWeekStarts(anchor: number, weekStart: number): number[] {
  const first = startOfWeekDay(monthStartDay(anchor), weekStart)
  const last = addMonthsToDay(monthStartDay(anchor), 1) - 1
  return Array.from({ length: Math.ceil((last - first + 1) / 7) }, (_, index) => first + index * 7)
}
