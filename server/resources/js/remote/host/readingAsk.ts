import type { ReadingView } from '@/types/api'

export type Next = 'ask' | 'leave' | 'given' | 'denied'

export function settled(found: ReadingView, { isPressed, isLeft }: { isPressed: boolean; isLeft: boolean }): Next {
  if (found.state === 'switchedOff') return 'denied'
  if (found.state === 'given' && found.asks.every((kind) => found.kinds.includes(kind))) return 'given'
  if (isPressed) return 'ask'
  if (found.state === 'refused') return 'denied'
  return isLeft ? 'leave' : 'ask'
}
