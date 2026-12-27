import { awaitStay } from './stayed'

const asking = new Set<() => boolean>()

export const asksBeforeUnload = (): boolean => [...asking].some((asks) => asks())

export function beforeUnload(asks: () => boolean): () => void {
  const unload = (event: BeforeUnloadEvent) => {
    if (!asks()) return
    event.preventDefault()
    awaitStay()
  }
  asking.add(asks)
  window.addEventListener('beforeunload', unload)
  return () => {
    asking.delete(asks)
    window.removeEventListener('beforeunload', unload)
  }
}

export function whenPageEnds(run: () => void): () => void {
  window.addEventListener('pagehide', run)
  return () => window.removeEventListener('pagehide', run)
}
