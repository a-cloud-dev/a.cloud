import { useEffect, type RefObject } from 'react'

export function useTouchLock(ref: RefObject<HTMLElement | null>, locked: RefObject<boolean>): void {
  useEffect(() => {
    const element = ref.current
    if (!element) return
    const block = (event: TouchEvent) => {
      if (locked.current && event.cancelable) event.preventDefault()
    }
    element.addEventListener('touchmove', block, { passive: false })
    return () => element.removeEventListener('touchmove', block)
  }, [ref, locked])
}
