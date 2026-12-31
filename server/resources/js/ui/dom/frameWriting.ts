import { createSignal } from '@/store'
import { every } from '../timers'
import { LEFT_MS, PAUSE_MS } from './writing'

const HEARD_PER_SECOND = 10
const SECOND_MS = 1000

type Written = { frame: HTMLIFrameElement; until: number; heldUntil: number }

export type FrameWriting = { wrote: () => void; left: () => void; stop: () => void }

const written = new WeakMap<object, Written>()
const changed = createSignal()

const writtenIn = (owner: object): Written | undefined => {
  const found = written.get(owner)
  return found?.frame.isConnected === true ? found : undefined
}

export const frameWrittenUntil = (owner: object): number => writtenIn(owner)?.until ?? 0

export const frameHeldUntil = (owner: object): number => writtenIn(owner)?.heldUntil ?? 0

export const subscribeFrameWriting = changed.subscribe

export function watchFrameWriting(owner: object, frame: HTMLIFrameElement): FrameWriting {
  let heard: number[] = []
  const isTooOften = () => {
    const now = performance.now()
    heard = [...heard.filter((at) => now - at < SECOND_MS), now].slice(-HEARD_PER_SECOND - 1)
    return heard.length > HEARD_PER_SECOND
  }
  const holds = (until: number, heldUntil: number) => {
    written.set(owner, { frame, until, heldUntil })
    changed.tell()
  }
  const isHeld = () => written.get(owner)?.frame === frame && frameHeldUntil(owner) > performance.now()
  const left = () => {
    const soon = performance.now() + LEFT_MS
    if (isHeld()) holds(Math.min(frameWrittenUntil(owner), soon), Math.min(frameHeldUntil(owner), soon))
  }
  const elsewhere = () => {
    if (document.activeElement !== frame) left()
  }
  window.addEventListener('focus', elsewhere)
  document.addEventListener('focusin', elsewhere)
  const stopLooking = every(elsewhere, SECOND_MS)
  return {
    wrote: () => {
      if (!isTooOften() && document.activeElement === frame) holds(performance.now() + PAUSE_MS, Infinity)
    },
    left: () => {
      if (!isTooOften()) left()
    },
    stop: () => {
      stopLooking()
      window.removeEventListener('focus', elsewhere)
      document.removeEventListener('focusin', elsewhere)
      if (written.get(owner)?.frame === frame) written.delete(owner)
    },
  }
}
