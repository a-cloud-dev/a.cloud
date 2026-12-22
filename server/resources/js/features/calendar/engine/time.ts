import { MS_HOUR, MS_MINUTE } from '@/ui/schedule/time'

export * from '@/ui/schedule/time'

export function parseLocal(text: string): number {
  const match = /^(\d{4})-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2})(?::(\d{2}))?)?/.exec(text)
  if (!match) return Number.NaN
  const [, y, mo, d, h = '0', mi = '0', s = '0'] = match
  return Date.UTC(Number(y), Number(mo) - 1, Number(d), Number(h), Number(mi), Number(s))
}

export function formatLocal(local: number): string {
  return new Date(local).toISOString().slice(0, 19)
}

export type Duration = { days: number; ms: number }

export function parseDuration(text: string): Duration {
  const match = /^P(?:(\d+)W)?(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+(?:\.\d+)?)S)?)?$/.exec(text)
  if (!match) return { days: 0, ms: 0 }
  const [, w = '0', d = '0', h = '0', m = '0', s = '0'] = match
  return {
    days: Number(w) * 7 + Number(d),
    ms: Number(h) * MS_HOUR + Number(m) * MS_MINUTE + Math.round(Number(s) * 1000),
  }
}

export function formatDuration(duration: Duration): string {
  const hours = Math.floor(duration.ms / MS_HOUR)
  const minutes = Math.floor((duration.ms % MS_HOUR) / MS_MINUTE)
  const seconds = Math.round((duration.ms % MS_MINUTE) / 1000)
  const date = duration.days > 0 ? `${duration.days}D` : ''
  const time = `${hours > 0 ? `${hours}H` : ''}${minutes > 0 ? `${minutes}M` : ''}${seconds > 0 ? `${seconds}S` : ''}`
  if (!date && !time) return 'PT0S'
  return `P${date}${time ? `T${time}` : ''}`
}
