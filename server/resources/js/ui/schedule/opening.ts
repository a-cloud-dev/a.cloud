import type { ScheduleWorkHours } from './types'

const MORNING = 450
const BEFORE_NOW = 180

export function openingMinute(now: number | null, { startMinute, endMinute }: ScheduleWorkHours): number {
  if (now === null) return MORNING
  const isOutside = now < startMinute || now >= endMinute
  const above = Math.max(0, now - BEFORE_NOW)
  return isOutside ? above : Math.min(MORNING, above)
}
