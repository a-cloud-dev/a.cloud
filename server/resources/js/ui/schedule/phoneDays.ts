import { daysFrom, weekdayShown } from './range'
import { startOfWeekDay } from './time'

const SHOWN = 3

export type PhoneDays = { days: number[]; earlier: number; later: number }

export function phoneDays(anchor: number, weekStart: number, hidden: readonly number[]): PhoneDays {
  const first = startOfWeekDay(anchor, weekStart)
  const week = daysFrom(first, 7)
  const open = week.filter((day) => weekdayShown(day, hidden))
  const visible = open.length > 0 ? open : week
  const at = Math.min(visible.filter((day) => day < anchor).length, visible.length - 1)
  const start = Math.min(Math.floor(at / SHOWN) * SHOWN, Math.max(0, visible.length - SHOWN))
  const earlier = start === 0 ? first - 1 : (visible[Math.floor((start - 1) / SHOWN) * SHOWN] ?? first)
  return { days: visible.slice(start, start + SHOWN), earlier, later: visible[start + SHOWN] ?? first + 7 }
}
