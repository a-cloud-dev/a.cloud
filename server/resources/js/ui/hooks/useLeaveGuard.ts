import { useEffect, useEffectEvent, useRef, useState } from 'react'
import { router } from '@inertiajs/react'

export function useCloseOnLeave(source: object, close: () => void): void {
  const closed = useEffectEvent(close)
  useEffect(() => () => closed(), [source])
}

export function useLeaveGuard(root: string): { asked: URL | null; stay: () => void; leave: () => void } {
  const [asked, ask] = useState<URL | null>(null)
  const allowedRef = useRef(false)
  const inside = useEffectEvent((url: URL) => {
    const path = new URL(root, location.origin).pathname.replace(/\/$/, '')
    return url.pathname === path || url.pathname.startsWith(`${path}/`)
  })

  useEffect(() => {
    const unload = (event: BeforeUnloadEvent) => event.preventDefault()
    window.addEventListener('beforeunload', unload)
    const stop = router.on('before', (event) => {
      const { visit } = event.detail
      if (allowedRef.current || visit.prefetch || inside(visit.url)) return
      event.preventDefault()
      ask(visit.url)
    })
    return () => {
      window.removeEventListener('beforeunload', unload)
      stop()
    }
  }, [])

  const leave = () => {
    if (asked === null) return
    allowedRef.current = true
    router.visit(asked.href, { onFinish: () => (allowedRef.current = false) })
    ask(null)
  }
  return { asked, stay: () => ask(null), leave }
}
