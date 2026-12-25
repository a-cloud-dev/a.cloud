import { useState, type ComponentType } from 'react'
import { useWhileMounted } from './hooks/useWhileMounted'
import { createStore, useStore } from './store'

type ReadyView<P> = { View: ComponentType<P>; prepare: () => Promise<void> }

export function readyView<P extends object>(load: () => Promise<ComponentType<P>>): ReadyView<P> {
  const loaded = createStore<ComponentType<P> | null>(null)
  let loading: Promise<void> | null = null

  const fetched = async () => {
    try {
      loaded.set(await load())
    } finally {
      loading = null
    }
  }
  const prepare = (): Promise<void> => (loaded.get() ? Promise.resolve() : (loading ??= fetched()))

  function View(props: P) {
    const Loaded = useStore(loaded)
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
