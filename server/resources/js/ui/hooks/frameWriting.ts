import { LEFT_MS, PAUSE_MS } from './writing'

const HEARD_PER_SECOND = 10
const SECOND_MS = 1000

type Written = { frame: HTMLIFrameElement; until: number }

export type FrameWriting = { wrote: () => void; left: () => void; stop: () => void }

const written = new WeakMap<object, Written>()
const listeners = new Set<() => void>()

export const frameWrittenUntil = (owner: object): number => {
  const found = written.get(owner)
  return found?.frame.isConnected === true ? found.until : 0
}

export function subscribeFrameWriting(listener: () => void): () => void {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}

export function watchFrameWriting(owner: object, frame: HTMLIFrameElement): FrameWriting {
  let heard: number[] = []
  const isTooOften = () => {
    const now = performance.now()
    heard = [...heard.filter((at) => now - at < SECOND_MS), now].slice(-HEARD_PER_SECOND - 1)
    return heard.length > HEARD_PER_SECOND
  }
  const holds = (until: number) => {
    written.set(owner, { frame, until })
    listeners.forEach((listener) => listener())
  }
  const isWritten = () => written.get(owner)?.frame === frame && frameWrittenUntil(owner) > performance.now()
  const left = () => {
    if (isWritten()) holds(Math.min(frameWrittenUntil(owner), performance.now() + LEFT_MS))
  }
  const elsewhere = () => {
    if (document.activeElement !== frame) left()
  }
  window.addEventListener('focus', elsewhere)
  document.addEventListener('focusin', elsewhere)
  return {
    wrote: () => {
      if (!isTooOften() && document.activeElement === frame) holds(performance.now() + PAUSE_MS)
    },
    left: () => {
      if (!isTooOften()) left()
    },
    stop: () => {
      window.removeEventListener('focus', elsewhere)
      document.removeEventListener('focusin', elsewhere)
      if (written.get(owner)?.frame === frame) written.delete(owner)
    },
  }
}
