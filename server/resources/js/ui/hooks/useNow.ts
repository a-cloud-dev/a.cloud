import { useSyncExternalStore } from 'react'
import { every } from '../timers'

const TICK_MS = 20_000
const MINUTE_MS = 60_000

const subscribe = (tell: () => void) => every(tell, TICK_MS)
const thisMinute = () => Math.floor(Date.now() / MINUTE_MS) * MINUTE_MS

export function useNow(): number {
  return useSyncExternalStore(subscribe, thisMinute, thisMinute)
}
