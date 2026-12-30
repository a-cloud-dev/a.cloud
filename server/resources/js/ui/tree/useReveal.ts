import { useLayoutEffect, useRef } from 'react'
import { showInMiddle } from '../dom/bringIntoSight'

export function useReveal<T extends HTMLElement>(active: boolean, onlyIn?: string) {
  const ref = useRef<T>(null)
  const isDrawn = useRef(false)
  useLayoutEffect(() => {
    const element = ref.current
    if (active && element && (onlyIn === undefined || element.closest(onlyIn))) {
      if (isDrawn.current) element.scrollIntoView({ block: 'nearest' })
      else showInMiddle(element)
    }
    isDrawn.current = true
  }, [active, onlyIn])
  return ref
}
