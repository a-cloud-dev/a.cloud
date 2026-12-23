import { useEffect, useEffectEvent } from 'react'

export function useWhileMounted(key: string, start: () => () => void): void {
  const run = useEffectEvent(start)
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
