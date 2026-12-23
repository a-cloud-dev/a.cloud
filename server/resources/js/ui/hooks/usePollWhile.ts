import { useEffect } from 'react'
import { usePoll } from '@inertiajs/react'

export function usePollWhile(active: boolean, everyMs: number) {
  const { start, stop } = usePoll(everyMs, {}, { autoStart: false })
  useEffect(() => {
    if (!active) return
    start()
    return stop
  }, [active, start, stop])
}
