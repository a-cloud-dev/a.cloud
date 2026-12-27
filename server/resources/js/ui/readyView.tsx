import { useEffect, useState, type ComponentType, type ReactNode } from 'react'
import { createStore, useStore } from '@/store'

type ReadyView<P> = { View: ComponentType<P>; prepare: () => Promise<void> }

export function readyView<P extends object>(load: () => Promise<ComponentType<P>>, fallback: ReactNode = null): ReadyView<P> {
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
    useEffect(() => {
      prepare().catch((reason: unknown) => setFailure({ reason }))
    }, [])
    if (failure) throw failure.reason
    return Loaded ? <Loaded {...props} /> : fallback
  }

  return { View, prepare }
}
