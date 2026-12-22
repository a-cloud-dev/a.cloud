import type { ChatMessage } from '@/types/api'

export type TimelineRow = { kind: 'day'; key: string; at: number } | { kind: 'message'; key: string; message: ChatMessage; first: boolean }

export const GROUP_GAP_MS = 5 * 60 * 1000

export function toMillis(at: number): number {
  return at < 100_000_000_000 ? at * 1000 : at
}

export function dayKey(at: number): string {
  const date = new Date(toMillis(at))
  return `${date.getFullYear()}-${date.getMonth() + 1}-${date.getDate()}`
}

export function dayDistance(at: number, now: number): number {
  const start = (value: number) => {
    const date = new Date(value)
    return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime()
  }
  return Math.round((start(now) - start(toMillis(at))) / 86_400_000)
}

export function continues(previous: ChatMessage, next: ChatMessage): boolean {
  return (
    previous.sender === next.sender &&
    previous.kind !== 'state' &&
    next.kind !== 'state' &&
    dayKey(previous.at) === dayKey(next.at) &&
    toMillis(next.at) - toMillis(previous.at) <= GROUP_GAP_MS
  )
}

export function timelineRows(messages: readonly ChatMessage[], firstUnread: string | null): TimelineRow[] {
  const rows: TimelineRow[] = []
  let previous: ChatMessage | null = null
  for (const message of messages) {
    if (previous === null || dayKey(previous.at) !== dayKey(message.at)) rows.push({ kind: 'day', key: `day-${dayKey(message.at)}`, at: message.at })
    rows.push({ kind: 'message', key: message.id, message, first: previous === null || firstUnread === message.id || !continues(previous, message) })
    previous = message
  }
  return rows
}
