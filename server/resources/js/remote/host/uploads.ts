import { createStore } from '@/ui/store'

export function createUploads() {
  const { get, set, subscribe } = createStore(0)
  return {
    count: get,
    subscribe,
    track: <T>(upload: Promise<T>): Promise<T> => {
      set(get() + 1)
      return upload.finally(() => set(get() - 1))
    },
  }
}
