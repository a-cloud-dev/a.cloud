import { useEffect, useEffectEvent, useRef, useState } from 'react'
import { router } from '@inertiajs/react'
import type { PendingVisit } from '@inertiajs/core'
import { beforeUnload } from '../../ui/dom/beforeUnload'
import { tellStayed } from '../../ui/dom/stayed'
import { askBeforeBack } from '../../ui/hooks/useBackCloses'

type Holds = { visit: (visit: PendingVisit) => boolean; closing: () => boolean; back: (url: URL) => boolean }

export function useLeaving(holds: Holds): { asked: boolean; stay: () => void; leave: () => void } {
  const [go, ask] = useState<{ run: () => void } | null>(null)
  const allowedRef = useRef(false)
  const holdsVisit = useEffectEvent((visit: PendingVisit) => !allowedRef.current && holds.visit(visit))
  const holdsClosing = useEffectEvent(() => holds.closing())
  const holdsBack = useEffectEvent((url: URL) => holds.back(url))

  useEffect(() => {
    const ends = [
      beforeUnload(() => holdsClosing()),
      router.on('before', (event) => {
        const next = event.detail.visit
        if (!holdsVisit(next)) return
        event.preventDefault()
        ask({ run: () => router.visit(next.url.href, { method: next.method, data: next.data, replace: next.replace }) })
      }),
      askBeforeBack({ asks: (url) => holdsBack(url), ask: (run) => ask({ run }) }),
    ]
    return () => ends.forEach((end) => end())
  }, [])

  const leave = () => {
    allowedRef.current = true
    go?.run()
    allowedRef.current = false
    ask(null)
  }
  const stay = () => {
    ask(null)
    tellStayed()
  }
  return { asked: go !== null, stay, leave }
}
