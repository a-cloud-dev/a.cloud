import { useEffect, useLayoutEffect, useRef } from 'react'
import { useCreated } from '@/ui/hooks/useCreated'

export function useUnasked(unaskedNow: boolean, dismiss: () => void): boolean {
  const unasked = useCreated(() => unaskedNow)
  const dismissRef = useRef(dismiss)
  useLayoutEffect(() => {
    dismissRef.current = dismiss
  })
  useEffect(() => {
    if (unasked) dismissRef.current()
  }, [unasked])
  return unasked
}
