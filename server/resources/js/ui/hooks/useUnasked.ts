import { useEffect, useLayoutEffect, useRef, useState } from 'react'

export function useAtFirstDraw<T>(value: T): T {
  const [first] = useState(value)
  return first
}

export function useUnasked(unaskedNow: boolean, dismiss: () => void): boolean {
  const unasked = useAtFirstDraw(unaskedNow)
  const dismissRef = useRef(dismiss)
  useLayoutEffect(() => {
    dismissRef.current = dismiss
  })
  useEffect(() => {
    if (unasked) dismissRef.current()
  }, [unasked])
  return unasked
}
