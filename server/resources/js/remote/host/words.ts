import { useSyncExternalStore } from 'react'
import type { Session } from './session.ts'

type Tell = (key: string, isWritten: boolean) => void

const held = new WeakMap<Session, ReadonlySet<string>>()
const tells = new WeakMap<Session, Tell>()
const listeners = new Set<() => void>()

export const holdsWords = (session: Session): boolean => (held.get(session)?.size ?? 0) > 0

export const isTelling = (session: Session): boolean => session.state().failure === null && (session.sequence() > session.state().ack || session.isBusy())

export function wordsOf(session: Session): Tell {
  const known = tells.get(session)
  if (known) return known
  const tell: Tell = (key, isWritten) => {
    const others = [...(held.get(session) ?? [])].filter((other) => other !== key)
    held.set(session, new Set(isWritten ? [...others, key] : others))
    listeners.forEach((listener) => listener())
  }
  tells.set(session, tell)
  return tell
}

export function subscribeWords(listener: () => void): () => void {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}

export const useHoldsWords = (session: Session): boolean => useSyncExternalStore(subscribeWords, () => holdsWords(session))
