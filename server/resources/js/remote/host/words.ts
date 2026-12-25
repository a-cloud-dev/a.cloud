import { useSyncExternalStore } from 'react'
import type { Session } from './session.ts'

type Place = 'page' | 'window'
type Tell = (key: string, isWritten: boolean) => void
type Held = Readonly<Record<Place, ReadonlySet<string>>>

const NOTHING: Held = { page: new Set(), window: new Set() }
const held = new WeakMap<Session, Held>()
const tells = new WeakMap<Session, Readonly<Record<Place, Tell>>>()
const listeners = new Set<() => void>()

const heldIn = (session: Session): Held => held.get(session) ?? NOTHING

export const holdsPageWords = (session: Session): boolean => heldIn(session).page.size > 0

export const holdsWords = (session: Session): boolean => holdsPageWords(session) || heldIn(session).window.size > 0

const tellOf = (session: Session, place: Place): Tell => (key, isWritten) => {
  const before = heldIn(session)
  const others = [...before[place]].filter((other) => other !== key)
  held.set(session, { ...before, [place]: new Set(isWritten ? [...others, key] : others) })
  listeners.forEach((listener) => listener())
}

export function wordsOf(session: Session, place: Place): Tell {
  const known = tells.get(session) ?? { page: tellOf(session, 'page'), window: tellOf(session, 'window') }
  tells.set(session, known)
  return known[place]
}

export function subscribeWords(listener: () => void): () => void {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}

export const useHoldsWords = (session: Session): boolean => useSyncExternalStore(subscribeWords, () => holdsWords(session))
