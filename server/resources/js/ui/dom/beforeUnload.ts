export function beforeUnload(asks: () => boolean): () => void {
  const unload = (event: BeforeUnloadEvent) => {
    if (asks()) event.preventDefault()
  }
  window.addEventListener('beforeunload', unload)
  return () => window.removeEventListener('beforeunload', unload)
}

export function whenPageEnds(run: () => void): () => void {
  window.addEventListener('pagehide', run)
  return () => window.removeEventListener('pagehide', run)
}
