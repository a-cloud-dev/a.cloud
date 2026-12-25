import { useEffect, useEffectEvent, type RefObject } from 'react'

export function useTouchLock(ref: RefObject<HTMLElement | null>, isLocked: () => boolean): void {
  const block = useEffectEvent((event: Event) => {
    if (isLocked() && event.cancelable) event.preventDefault()
  })
  useEffect(() => {
    const element = ref.current
    if (!element) return
    const move = (event: Event) => block(event)
    element.addEventListener('touchmove', move, { passive: false })
    return () => element.removeEventListener('touchmove', move)
  }, [ref])
}
