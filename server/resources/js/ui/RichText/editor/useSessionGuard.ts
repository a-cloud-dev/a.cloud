import { useLayoutEffect, useRef } from 'react'

export function useSessionGuard(owner: unknown, active: boolean): () => () => boolean {
  const current = useRef<object | null>(null)
  useLayoutEffect(() => {
    current.current = active ? { owner } : null
    return () => {
      current.current = null
    }
  }, [owner, active])
  return () => {
    const started = current.current
    return () => started !== null && current.current === started
  }
}
