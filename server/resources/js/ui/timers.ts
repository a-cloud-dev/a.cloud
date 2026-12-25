export function later(run: () => void, ms: number): () => void {
  const id = setTimeout(run, ms)
  return () => clearTimeout(id)
}

export function frame(run: (time: number) => void): () => void {
  const id = requestAnimationFrame(run)
  return () => cancelAnimationFrame(id)
}

export function every(run: () => void, ms: number): () => void {
  const id = setInterval(run, ms)
  return () => clearInterval(id)
}

export function whenIdle(run: () => void, atLatestMs: number): () => void {
  if (typeof requestIdleCallback === 'undefined') return later(run, atLatestMs)
  const id = requestIdleCallback(run, { timeout: atLatestMs })
  return () => cancelIdleCallback(id)
}
