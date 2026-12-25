import { useEffect, useEffectEvent } from 'react'

export function useWhileMounted(start: () => () => void, key = ''): void {
  const run = useEffectEvent(start)
  useEffect(() => run(), [key])
}

export function useHearing<T>(follow: (hear: (value: T) => void) => () => void, heard: (value: T) => void, key = ''): void {
  const hear = useEffectEvent(heard)
  const run = useEffectEvent(() => follow((value) => hear(value)))
  useEffect(() => run(), [key])
}

export function useOnPageHide(leave: () => void): void {
  const run = useEffectEvent(leave)
  useEffect(() => {
    const hidden = () => run()
    window.addEventListener('pagehide', hidden)
    return () => window.removeEventListener('pagehide', hidden)
  }, [])
}
