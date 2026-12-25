import { useState, useSyncExternalStore, type ComponentType } from 'react'
import { useWhileMounted } from './hooks/useWhileMounted'

type ReadyView<P> = { View: ComponentType<P>; prepare: () => Promise<void> }

export function readyView<P extends object>(load: () => Promise<ComponentType<P>>): ReadyView<P> {
  let loaded: ComponentType<P> | null = null
  let loading: Promise<void> | null = null
  const listeners = new Set<() => void>()

  const fetched = async () => {
    try {
      loaded = await load()
      listeners.forEach((listener) => listener())
    } finally {
      loading = null
    }
  }
  const prepare = (): Promise<void> => (loaded ? Promise.resolve() : (loading ??= fetched()))
  const subscribe = (listener: () => void) => {
    listeners.add(listener)
    return () => listeners.delete(listener)
  }

  function View(props: P) {
    const Loaded = useSyncExternalStore(subscribe, () => loaded, () => null)
    const [failure, setFailure] = useState<{ reason: unknown } | null>(null)
    useWhileMounted(() => {
      prepare().catch((reason: unknown) => setFailure({ reason }))
      return () => undefined
    })
    if (failure) throw failure.reason
    return Loaded ? <Loaded {...props} /> : null
  }

  return { View, prepare }
}
