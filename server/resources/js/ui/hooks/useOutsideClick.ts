import { useEffect, useEffectEvent, type RefObject } from 'react'
import { useFrameEntered } from './useFrameEntered'

export function useOutsideClick(ref: RefObject<HTMLElement | null>, onOutside: () => void, enabled: boolean): void {
  const handle = useEffectEvent(onOutside)
  useFrameEntered(onOutside, enabled)
  useEffect(() => {
    if (!enabled) return
    const listener = (event: PointerEvent) => {
      if (ref.current && event.target instanceof Node && !ref.current.contains(event.target)) handle()
    }
    document.addEventListener('pointerdown', listener)
    return () => document.removeEventListener('pointerdown', listener)
  }, [ref, enabled])
}
