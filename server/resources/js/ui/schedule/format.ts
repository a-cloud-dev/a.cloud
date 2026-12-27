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
  timeTight: (ms: number) => string
  timeIn: (ms: number, zone: string) => string
  timeRange: (startMs: number, endMs: number) => string
  hourLabel: (hour: number) => string
  hourLabelIn: (ms: number, zone: string) => string
  weekdayShort: (day: number) => string
  weekdayLong: (day: number) => string
  dayNumber: (day: number) => string
  dayLong: (day: number) => string
  dayMedium: (day: number) => string
  monthYear: (day: number) => string
  monthLong: (day: number) => string
  dayMonth: (day: number) => string
  rangeTitle: (firstDay: number, lastDay: number) => string
  dateTimeRange: (startMs: number, endMs: number, allDay: boolean, startDay: number, endDay: number) => string
  zoneName: (zone: string, ms: number) => string
  hour12: boolean
}

export function clockLocale(locale: string, clock: 'auto' | '12' | '24'): string {
  if (clock === 'auto') return locale
  return `${locale}-u-hc-${clock === '12' ? 'h12' : 'h23'}`
}

function tight(parts: readonly Intl.DateTimeFormatPart[]): string {
  const part = (type: Intl.DateTimeFormatPartTypes) => parts.find((candidate) => candidate.type === type)?.value ?? ''
  const minute = part('minute')
  return `${part('hour')}${minute === '00' ? '' : `:${minute}`}${part('dayPeriod').toLowerCase()}`
}

export function makeFormatter(locale: string, zone: string): Formatter {
  const utc = (day: number) => new Date(day * MS_DAY)
  const day = (options: Intl.DateTimeFormatOptions) => (value: number) => formatter(locale, 'UTC', options).format(utc(value))
  const hour12 = formatter(locale, zone, { hour: 'numeric' }).resolvedOptions().hour12 === true
  const clock: Intl.DateTimeFormatOptions = { hour: hour12 ? 'numeric' : '2-digit', minute: '2-digit' }
  const timeIn = (ms: number, other: string) => formatter(locale, other, clock).format(ms)
  const time = (ms: number) => timeIn(ms, zone)
  const timeTight = (ms: number) => (hour12 ? tight(formatter(locale, zone, clock).formatToParts(ms)) : time(ms))
  const dateOf = (ms: number) => formatter(locale, zone, { dateStyle: 'short' }).format(ms)
  const timeRange = (startMs: number, endMs: number) => (hour12 && dateOf(startMs) === dateOf(endMs) ? formatter(locale, zone, clock).formatRange(startMs, endMs) : `${time(startMs)} – ${time(endMs)}`)
  const hourLabelIn = (ms: number, other: string) => formatter(locale, other, hour12 ? { hour: 'numeric' } : clock).format(ms)
  const monthYear = day({ month: 'long', year: 'numeric' })
  const monthLong = day({ month: 'long' })
  const thisYear = new Date().getUTCFullYear()
  const dated = (options: Intl.DateTimeFormatOptions) => (value: number) => day(utc(value).getUTCFullYear() === thisYear ? options : { ...options, year: 'numeric' })(value)
  const dayMedium = dated({ weekday: 'short', day: 'numeric', month: 'short' })
  const dayLong = dated({ weekday: 'long', day: 'numeric', month: 'long' })
  return {
    time,
    timeTight,
    timeIn,
    timeRange,
    hourLabel: (hour) => hourLabelIn(Date.UTC(2024, 0, 1, hour), 'UTC'),
    hourLabelIn,
    weekdayShort: day({ weekday: 'short' }),
    weekdayLong: day({ weekday: 'long' }),
    dayNumber: day({ day: 'numeric' }),
    dayLong,
    dayMedium,
    monthYear,
    monthLong,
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
        return last > startDay ? `${dayMedium(startDay)} – ${dayMedium(last)}` : dayLong(startDay)
      }
      const sameDay = startDay === endDay - 1 || startDay >= endDay
      return sameDay
        ? `${dayLong(startDay)}  ·  ${timeRange(startMs, endMs)}`
        : `${dayMedium(startDay)} ${time(startMs)} – ${dayMedium(endDay - 1)} ${time(endMs)}`
    },
    zoneName: (other, ms) => formatter(locale, other, { timeZoneName: 'short' }).formatToParts(ms).find((part) => part.type === 'timeZoneName')?.value ?? other,
    hour12,
  }
}
