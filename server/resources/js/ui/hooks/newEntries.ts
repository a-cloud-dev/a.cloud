import { useEffect } from 'react'
import type { MenuEntry } from '../Menu'
import { createStore, useStore } from '../store'

const contributions = createStore<ReadonlyMap<string, readonly MenuEntry[]>>(new Map())

export function useContributeNewEntries(source: string, entries: readonly MenuEntry[]): void {
  useEffect(() => {
    contributions.set(new Map(contributions.get()).set(source, entries))
    return () => {
      const next = new Map(contributions.get())
      next.delete(source)
      contributions.set(next)
    }
  }, [source, entries])
}

export function useContributedNewEntries(): readonly MenuEntry[] {
  return [...useStore(contributions).values()].flat()
}
