import { useEffect, useEffectEvent, useRef, useState } from 'react'
import { router } from '@inertiajs/react'
import type { PageProps, PendingVisit } from '@inertiajs/core'

export function useWhileShown(source: object, shown: () => void, left: () => void): void {
  const opened = useEffectEvent(shown)
  const closed = useEffectEvent(left)
  useEffect(() => {
    opened()
    return () => closed()
  }, [source])
}

export function useAskBeforeUnload(isAsked: boolean): void {
  useEffect(() => (isAsked ? askBeforeUnload() : undefined), [isAsked])
}

function askBeforeUnload(): () => void {
  const unload = (event: BeforeUnloadEvent) => event.preventDefault()
  window.addEventListener('beforeunload', unload)
  return () => window.removeEventListener('beforeunload', unload)
}

export function useArrivals(arrived: (props: PageProps) => void): void {
  const run = useEffectEvent(arrived)
  useEffect(
    () =>
      router.on('navigate', (event) => {
        run(event.detail.page.props)
      }),
    [],
  )
}

export function useLeaveGuard(asks: (url: URL) => boolean): { asked: boolean; stay: () => void; leave: () => void } {
  const [visit, ask] = useState<PendingVisit | null>(null)
  const allowedRef = useRef(false)
  const wanted = useEffectEvent(asks)

  useEffect(() => {
    const release = askBeforeUnload()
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
