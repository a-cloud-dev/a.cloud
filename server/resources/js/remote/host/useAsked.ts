import { useEffect, useEffectEvent, useState, useSyncExternalStore } from 'react'
import { useCreated } from '@/ui/hooks/useCreated'
import type { Session } from './session.ts'

type Wanted = { isWanted: boolean; covers: boolean; linked: boolean; dismiss: (() => void) | undefined }
type Closed = { acts: number; address: string; isGone: boolean }

export function useAsked(session: Session, { isWanted, covers, linked, dismiss }: Wanted): { isShown: boolean; close: () => void } {
  const acts = useSyncExternalStore(session.subscribe, session.acts)
  const before = useCreated(session.acts)
  const [closed, setClosed] = useState<Closed | null>(null)
  if (closed && !closed.isGone && !isWanted) setClosed({ ...closed, isGone: true })
  const hasActed = acts > (closed?.acts ?? before)
  const isLed = linked && closed?.address !== location.href
  const isAsked = hasActed || isLed || (closed === null && !covers)
  const isUnasked = isWanted && !isAsked && (closed === null || closed.isGone)
  const refuse = useEffectEvent(() => dismiss?.())
  useEffect(() => {
    if (isUnasked) refuse()
  }, [isUnasked])
  const close = () => {
    dismiss?.()
    setClosed({ acts: session.acts(), address: location.href, isGone: false })
  }
  return { isShown: isWanted && isAsked, close }
}
