import { useSyncExternalStore } from 'react'

type Listener = () => void

export function createSignal() {
  const listeners = new Set<() => void>()
  return {
    tell: (): void => listeners.forEach((listener) => listener()),
    subscribe: (listener: Listener): Listener => {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
  }
}

export type Store<T> = { get: () => T; set: (next: T) => void; subscribe: (listener: Listener) => Listener }

export function createStore<T>(first: T): Store<T> {
  const { tell, subscribe } = createSignal()
  let value = first
  return {
    get: () => value,
    set: (next) => {
      if (Object.is(next, value)) return
      value = next
      tell()
    },
    subscribe,
  }
}

export function useStore<T>(store: Store<T>): T {
  return useSyncExternalStore(store.subscribe, store.get, store.get)
}
