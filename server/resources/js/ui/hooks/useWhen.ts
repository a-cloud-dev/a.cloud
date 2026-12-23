import { useEffect, useEffectEvent, useState } from 'react'
import { later } from '../timers'

export function useWhen(isTrue: boolean, run: () => void): void {
  const act = useEffectEvent(run)
  useEffect(() => {
    if (isTrue) act()
  }, [isTrue])
}

export function useRepeating(isRunning: boolean, ms: number, run: (done: () => void) => void): void {
  const [round, setRound] = useState(0)
  const act = useEffectEvent(() => run(() => setRound((count) => count + 1)))
  useEffect(() => (isRunning ? later(act, ms) : undefined), [isRunning, ms, round])
}

export function useAfter(ms: number): boolean {
  const [passed, setPassed] = useState(false)
  useEffect(() => later(() => setPassed(true), ms), [ms])
  return passed
}
