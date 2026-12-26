type Listener = () => void

const UNAUTHORIZED = 401
const listeners = new Set<Listener>()

export function onSignedOut(listener: Listener): () => void {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

export function noticeSignOut(status: number): void {
  if (status === UNAUTHORIZED) listeners.forEach((listener) => listener())
}
