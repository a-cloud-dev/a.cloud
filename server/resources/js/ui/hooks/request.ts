import { useSyncExternalStore } from 'react'

export type RequestChannel<T> = { ask: (value: T) => void; close: () => void; subscribe: (listener: () => void) => () => void; read: () => T | null }

export function requestChannel<T>(): RequestChannel<T> {
  let current: T | null = null
  const listeners = new Set<() => void>()
  const publish = (next: T | null) => {
    current = next
    listeners.forEach((listener) => listener())
  }
  return {
    ask: publish,
    close: () => publish(null),
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    read: () => current,
  }
}

export function useRequest<T>(channel: RequestChannel<T>): T | null {
  return useSyncExternalStore(channel.subscribe, channel.read, () => null)
}
