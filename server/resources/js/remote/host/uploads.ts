export function createUploads() {
  const listeners = new Set<() => void>()
  let running = 0
  const change = (by: number) => {
    running += by
    listeners.forEach((listener) => listener())
  }
  return {
    count: () => running,
    subscribe: (listener: () => void) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    track: <T>(upload: Promise<T>): Promise<T> => {
      change(1)
      return upload.finally(() => change(-1))
    },
  }
}
