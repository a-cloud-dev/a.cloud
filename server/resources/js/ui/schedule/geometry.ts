import type { Interval } from './machine'
import type { Config } from './machine'

export const GUTTER_PX = 56
export const PHONE_GUTTER_PX = 40
export const MIN_BLOCK_PX = 18
export const LANE_PX = 7
export const MINUTES_PER_DAY = 1440

export function machineConfig(hourHeight: number): Config {
  const snap = hourHeight < 34 ? 30 : hourHeight >= 96 ? 5 : 15
  return { snap, thresholdPx: 4, minLength: snap, defaultLength: 60, dayMinutes: MINUTES_PER_DAY }
}

export type PreviewSegment = { dayIndex: number; startMinute: number; endMinute: number; continuesBefore: boolean; continuesAfter: boolean }

export function previewSegments(interval: Interval, days: readonly number[]): PreviewSegment[] {
  const out: PreviewSegment[] = []
  days.forEach((day, dayIndex) => {
    const dayStart = day * MINUTES_PER_DAY
    const dayEnd = dayStart + MINUTES_PER_DAY
    if (interval.end <= dayStart || interval.start >= dayEnd) return
    out.push({
      dayIndex,
      startMinute: Math.max(interval.start, dayStart) - dayStart,
      endMinute: Math.min(interval.end, dayEnd) - dayStart,
      continuesBefore: interval.start < dayStart,
      continuesAfter: interval.end > dayEnd,
    })
  })
  return out
}

export function allDaySpan(interval: Interval, days: readonly number[]): { from: number; to: number } | null {
  const first = Math.floor(interval.start / MINUTES_PER_DAY)
  const last = Math.floor((interval.end - 1) / MINUTES_PER_DAY)
  const fromIndex = days.findIndex((day) => day >= first)
  if (fromIndex === -1 || days[0] === undefined) return null
  const lastIndex = days.reduce((found, day, index) => (day <= last ? index : found), -1)
  if (lastIndex < 0 || (days[days.length - 1] ?? 0) < first) return null
  return { from: Math.max(0, fromIndex), to: lastIndex }
}

export function minuteLabel(minuteOfDay: number): number {
  return Date.UTC(2024, 0, 1, 0, Math.round(minuteOfDay))
}

export function clamp(value: number, low: number, high: number): number {
  return Math.min(high, Math.max(low, value))
}

export const gutterColumns = (second: boolean) => ({ gridTemplateColumns: `${second ? '7rem' : '3.5rem'} 1fr` })
