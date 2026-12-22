import { useState, useSyncExternalStore } from 'react'
import type { Json } from '@a-cloud/ui/protocol'
import type { Session } from './session.ts'

export function useDraft<T extends Json>(session: Session, id: number, value: T, listens: boolean, event = 'change'): [T, (next: T) => void] {
  const [draft, setDraft] = useState<{ value: T; seq: number } | null>(null)
  const answered = useSyncExternalStore(session.subscribe, () => draft === null || session.state().ack >= draft.seq)
  const change = (next: T) => {
    if (listens) setDraft({ value: next, seq: session.emit(id, event, next) })
  }
  return [answered ? value : (draft?.value ?? value), change]
}
