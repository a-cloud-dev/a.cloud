import { useEffect, useEffectEvent, useRef } from 'react'

export function useAbortableRequest(): { begin: () => AbortController | null; finish: (controller: AbortController) => void } {
  const active = useRef<AbortController | null>(null)
  const cancel = useEffectEvent(() => {
    active.current?.abort()
    active.current = null
  })
  useEffect(() => () => cancel(), [])
  return {
    begin: () => {
      if (active.current) return null
      const controller = new AbortController()
      active.current = controller
      return controller
    },
    finish: (controller) => {
      if (active.current === controller) active.current = null
    },
  }
}
