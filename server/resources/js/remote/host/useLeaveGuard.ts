import { useEffect, useEffectEvent, useRef, useState } from 'react'
import { router } from '@inertiajs/react'
import type { PendingVisit } from '@inertiajs/core'
import { beforeUnload } from '../../ui/dom/beforeUnload'

export function useLeaveGuard(asks: (url: URL) => boolean): { asked: boolean; stay: () => void; leave: () => void } {
  const [visit, ask] = useState<PendingVisit | null>(null)
  const allowedRef = useRef(false)
  const wanted = useEffectEvent(asks)

  useEffect(() => {
    const release = beforeUnload(() => true)
    const stop = router.on('before', (event) => {
      const next = event.detail.visit
      if (allowedRef.current || next.prefetch || !wanted(next.url)) return
      event.preventDefault()
      ask(next)
    })
    return () => {
      release()
      stop()
    }
  }, [])

  const leave = () => {
    if (!visit) return
    allowedRef.current = true
    router.visit(visit.url.href, { method: visit.method, data: visit.data, replace: visit.replace })
    allowedRef.current = false
    ask(null)
  }
  return { asked: visit !== null, stay: () => ask(null), leave }
}
