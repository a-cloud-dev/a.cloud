import { useEffect, useEffectEvent, useLayoutEffect, useRef } from 'react'

export function useFed<T>(subscribe: (listener: () => void) => () => void, read: () => T | undefined, take: (fed: T) => void): void {
  const last = useRef<T | undefined>(undefined)
  const look = useEffectEvent(() => {
    const next = read()
    if (next === undefined || next === last.current) return
    last.current = next
    take(next)
  })
  useLayoutEffect(() => look(), [])
  useEffect(() => subscribe(() => look()), [subscribe])
}
