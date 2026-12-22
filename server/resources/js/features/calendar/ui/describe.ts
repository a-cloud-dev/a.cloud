import type { Formatter } from '@/ui/schedule/format'
import { dayNumberOfMinute, minuteOfDayOf } from './minutes'

export function minutesToLabel(range: { start: number; end: number; allDay: boolean }, fmt: Formatter): string {
  const startDay = dayNumberOfMinute(range.start)
  const lastDay = dayNumberOfMinute(range.end - 1)
  const date = fmt.dayLong(startDay)
  if (range.allDay) return lastDay > startDay ? `${fmt.dayMedium(startDay)} – ${fmt.dayMedium(lastDay)}` : date
  const at = (minute: number) => fmt.timeIn(Date.UTC(2024, 0, 1, 0, minuteOfDayOf(minute)), 'UTC')
  if (lastDay > startDay) return `${fmt.dayMedium(startDay)} ${at(range.start)} – ${fmt.dayMedium(lastDay)} ${at(range.end)}`
  return `${date}  ·  ${at(range.start)} – ${at(range.end)}`
}
