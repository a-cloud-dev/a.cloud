import { useEffect, useLayoutEffect, useRef } from 'react'

const MARK = 'acloudOverlay'

const marked = (state: unknown): boolean => typeof state === 'object' && state !== null && MARK in state

function swallow(event: PopStateEvent): void {
  event.stopImmediatePropagation()
}

export function useBackCloses(open: boolean, close: () => void): void {
  const closeRef = useRef(close)
  useLayoutEffect(() => {
    closeRef.current = close
  })
  useEffect(() => {
    if (!open) return
    const state: unknown = history.state
    history.pushState({ ...(typeof state === 'object' ? state : {}), [MARK]: true }, '')
    let popped = false
    const back = (event: PopStateEvent) => {
      if (marked(event.state)) return
      swallow(event)
      popped = true
      closeRef.current()
    }
    window.addEventListener('popstate', back, true)
    return () => {
      window.removeEventListener('popstate', back, true)
      if (popped || !marked(history.state)) return
      window.addEventListener('popstate', swallow, { capture: true, once: true })
      history.back()
    }
  }, [open])
}
