import { useState, useSyncExternalStore } from 'react'
import type { Json } from '@a-cloud/ui/protocol'
import { useTyping } from '@/remote/host/useTyping'
import { follow, hold, nothingHeld, shownOf, type Held, type Kind } from './held.ts'
import type { Session } from './session.ts'

type Change<T> = (next: T, seq?: number) => void

export function useSent<T extends Json>(session: Session, value: T, send: (next: T) => number | null, kind: Kind): [T, Change<T>] {
  const [held, setHeld] = useState<Held<T> | null>(null)
  const ack = useSyncExternalStore(session.subscribe, () => session.state().ack)
  const isBusy = useSyncExternalStore(session.subscribe, session.isBusy)
  const typing = useTyping()
  const next = held && follow(held, { value, ack, isBusy, isHere: typing.isHere, isTyping: typing.isTyping }, kind)
  if (next !== held) setHeld(next)
  const change: Change<T> = (wanted, seq) => {
    const sent = seq ?? send(wanted)
    setHeld((before) => hold(before ?? nothingHeld(value), wanted, sent))
    if (kind === 'typed') typing.typed()
  }
  return [next ? shownOf(next, value) : value, change]
}

export function useDraft<T extends Json>(session: Session, id: number, value: T, listens: boolean, event = 'change', kind: Kind = 'choice'): [T, (next: T) => void] {
  const [shown, change] = useSent(session, value, (next: T) => session.emit(id, event, next), kind)
  return [shown, (next) => (listens ? change(next) : undefined)]
}
