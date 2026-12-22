import { dayDistance, toMillis } from './model/group'
import type { ChatTranslator } from './messages'

const clocks = new Map<string, Intl.DateTimeFormat>()

function clockOf(locale: string): Intl.DateTimeFormat {
  const clock = clocks.get(locale) ?? new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' })
  clocks.set(locale, clock)
  return clock
}

export function timeText(at: number, locale: string): string {
  return clockOf(locale).format(toMillis(at))
}

export function dayText(at: number, now: number, t: ChatTranslator): string {
  const distance = dayDistance(at, now)
  if (distance === 0) return t('chat.today')
  if (distance === 1) return t('chat.yesterday')
  return new Intl.DateTimeFormat(t.locale, { weekday: 'long', day: 'numeric', month: 'long' }).format(toMillis(at))
}

export function sizeText(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}
