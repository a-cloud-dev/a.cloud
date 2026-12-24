import { useEffect, useEffectEvent } from 'react'

export function useFrameEntered(run: () => void, enabled: boolean): void {
  const entered = useEffectEvent(run)
  useEffect(() => {
    if (!enabled) return
    const look = () => {
      if (document.activeElement instanceof HTMLIFrameElement) entered()
    }
    window.addEventListener('blur', look)
    return () => window.removeEventListener('blur', look)
  }, [enabled])
}
