import { useEffect, useEffectEvent, useRef, useState } from 'react'
import { router } from '@inertiajs/react'
import type { PendingVisit } from '@inertiajs/core'
import { beforeUnload } from '../../ui/dom/beforeUnload'
import { askBeforeBack } from '../../ui/hooks/useBackCloses'
import { isOwnVisit } from '../../ui/dom/ownVisits'

const SIGN_OUT = '/logout'

const samePage = (url: URL, here: string): boolean => `${url.pathname}${url.search}` === here

const leaves = ({ method, url, only, prefetch }: PendingVisit, here: string): boolean =>
  !prefetch && (url.pathname === SIGN_OUT || (method === 'get' && only.length === 0 && !samePage(url, here)))

export function useUnsavedPage(here: string, isUnsaved: () => boolean): { asked: boolean; stay: () => void; leave: () => void } {
  const [go, ask] = useState<{ run: () => void } | null>(null)
  const allowedRef = useRef(false)
  const holds = useEffectEvent((leaving: () => boolean) => !allowedRef.current && leaving() && isUnsaved())
  const isElsewhere = useEffectEvent((url: URL) => !samePage(url, here))
  const isLeaving = useEffectEvent((visit: PendingVisit) => leaves(visit, here))

  useEffect(() => {
    const stay = beforeUnload(() => holds(() => true))
    const stop = router.on('before', (event) => {
      const next = event.detail.visit
      if (isOwnVisit() || !holds(() => isLeaving(next))) return
      event.preventDefault()
      ask({ run: () => router.visit(next.url.href, { method: next.method, data: next.data, replace: next.replace }) })
    })
    const release = askBeforeBack({ asks: (url) => holds(() => isElsewhere(url)), ask: (run) => ask({ run }) })
    return () => {
      stay()
      stop()
      release()
    }
  }, [])

  const leave = () => {
    allowedRef.current = true
    go?.run()
    allowedRef.current = false
    ask(null)
  }
  return { asked: go !== null, stay: () => ask(null), leave }
}
