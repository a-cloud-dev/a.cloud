import { daysFrom, weekdayShown } from './range'
import { startOfWeekDay } from './time'

const USUAL = 3

type PhoneDays = { days: number[]; earlier: number; later: number }

export function phoneDays(anchor: number, weekStart: number, hidden: readonly number[], count = USUAL): PhoneDays {
  const first = startOfWeekDay(anchor, weekStart)
  const week = daysFrom(first, 7)
  const open = week.filter((day) => weekdayShown(day, hidden))
  const visible = open.length > 0 ? open : week
  const at = Math.min(visible.filter((day) => day < anchor).length, visible.length - 1)
  const start = Math.min(Math.floor(at / count) * count, Math.max(0, visible.length - count))
  const earlier = start === 0 ? first - 1 : (visible[Math.floor((start - 1) / count) * count] ?? first)
  return { days: visible.slice(start, start + count), earlier, later: visible[start + count] ?? first + 7 }
}
