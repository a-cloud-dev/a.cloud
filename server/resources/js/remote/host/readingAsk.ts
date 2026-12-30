import type { ReadingView } from '@/types/api'

export type Next = 'ask' | 'leave' | 'given' | 'denied'

export function settled(found: ReadingView, { isPressed, hasAsked }: { isPressed: boolean; hasAsked: boolean }): Next {
  if (found.state === 'switchedOff') return 'denied'
  if (found.state === 'given' && found.asks.every((kind) => found.kinds.includes(kind))) return 'given'
  if (found.state === 'refused' && (hasAsked || !isPressed)) return 'denied'
  return hasAsked ? 'leave' : 'ask'
}
