import { useEffect, useRef } from 'react'

export function useFocusWhen<T extends HTMLElement>(active: boolean, initial = false) {
  const target = useRef<T>(null)
  const wasActive = useRef(initial ? false : active)
  useEffect(() => {
    if (active && !wasActive.current) target.current?.focus()
    wasActive.current = active
  }, [active])
  return target
}
