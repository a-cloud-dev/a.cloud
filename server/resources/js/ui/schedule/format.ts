import { MS_DAY } from './time'

const cache = new Map<string, Intl.DateTimeFormat>()

function formatter(locale: string, zone: string, options: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  const key = `${locale}|${zone}|${JSON.stringify(options)}`
  const known = cache.get(key)
  if (known) return known
  const created = new Intl.DateTimeFormat(locale, { ...options, timeZone: zone })
  cache.set(key, created)
  return created
}

export type Formatter = {
  time: (ms: number) => string
  timeIn: (ms: number, zone: string) => string
  hourLabel: (hour: number) => string
  hourLabelIn: (ms: number, zone: string) => string
  weekdayShort: (day: number) => string
  weekdayLong: (day: number) => string
  dayNumber: (day: number) => string
  dayLong: (day: number) => string
  dayMedium: (day: number) => string
  monthYear: (day: number) => string
  monthLong: (day: number) => string
  monthShort: (day: number) => string
  dayMonth: (day: number) => string
  rangeTitle: (firstDay: number, lastDay: number) => string
  dateTimeRange: (startMs: number, endMs: number, allDay: boolean, startDay: number, endDay: number) => string
  zoneName: (zone: string, ms: number) => string
  hour12: boolean
}

export function makeFormatter(locale: string, zone: string): Formatter {
  const utc = (day: number) => new Date(day * MS_DAY)
  const day = (options: Intl.DateTimeFormatOptions) => (value: number) => formatter(locale, 'UTC', options).format(utc(value))
  const hour12 = formatter(locale, zone, { hour: 'numeric' }).resolvedOptions().hour12 === true
  const time = (ms: number) => formatter(locale, zone, { hour: 'numeric', minute: '2-digit' }).format(ms)
  const timeIn = (ms: number, other: string) => formatter(locale, other, { hour: 'numeric', minute: '2-digit' }).format(ms)
  const hourLabelIn = (ms: number, other: string) => formatter(locale, other, hour12 ? { hour: 'numeric' } : { hour: '2-digit', minute: '2-digit' }).format(ms)
  const monthYear = day({ month: 'long', year: 'numeric' })
  const monthLong = day({ month: 'long' })
  const dayMedium = day({ weekday: 'short', day: 'numeric', month: 'short' })
  return {
    time,
    timeIn,
    hourLabel: (hour) => hourLabelIn(Date.UTC(2024, 0, 1, hour), 'UTC'),
    hourLabelIn,
    weekdayShort: day({ weekday: 'short' }),
    weekdayLong: day({ weekday: 'long' }),
    dayNumber: day({ day: 'numeric' }),
    dayLong: day({ weekday: 'long', day: 'numeric', month: 'long' }),
    dayMedium,
    monthYear,
    monthLong,
    monthShort: day({ month: 'short' }),
    dayMonth: day({ day: 'numeric', month: 'short' }),
    rangeTitle: (first, last) => {
      const a = utc(first)
      const b = utc(last)
      if (a.getUTCFullYear() !== b.getUTCFullYear()) return `${day({ month: 'short', year: 'numeric' })(first)} – ${day({ month: 'short', year: 'numeric' })(last)}`
      if (a.getUTCMonth() !== b.getUTCMonth()) return `${day({ month: 'short' })(first)} – ${day({ month: 'short', year: 'numeric' })(last)}`
      return monthYear(first)
    },
    dateTimeRange: (startMs, endMs, allDay, startDay, endDay) => {
      if (allDay) {
        const last = endDay - 1
        return last > startDay ? `${dayMedium(startDay)} – ${dayMedium(last)}` : dayLongOf(day, startDay)
      }
      const sameDay = startDay === endDay - 1 || startDay >= endDay
      return sameDay
        ? `${dayLongOf(day, startDay)}  ·  ${time(startMs)} – ${time(endMs)}`
        : `${dayMedium(startDay)} ${time(startMs)} – ${dayMedium(endDay - 1)} ${time(endMs)}`
    },
    zoneName: (other, ms) => formatter(locale, other, { timeZoneName: 'short' }).formatToParts(ms).find((part) => part.type === 'timeZoneName')?.value ?? other,
    hour12,
  }
}

function dayLongOf(day: (options: Intl.DateTimeFormatOptions) => (value: number) => string, value: number): string {
  return day({ weekday: 'long', day: 'numeric', month: 'long' })(value)
}
