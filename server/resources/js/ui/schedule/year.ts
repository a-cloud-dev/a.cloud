import { addMonthsToDay, monthStartDay, ymdOfDay } from './time'

const MONTHS = 12

export function yearMonths(anchor: number): number[] {
  const january = addMonthsToDay(monthStartDay(anchor), 1 - ymdOfDay(anchor).month)
  return Array.from({ length: MONTHS }, (_, month) => addMonthsToDay(january, month))
}
