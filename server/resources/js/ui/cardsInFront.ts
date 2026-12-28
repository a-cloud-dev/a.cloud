import { useEffect } from 'react'
import { createStore, useStore } from '@/store'

const owners = createStore<readonly string[]>([])

export function useCardInFront(owner: string | null): void {
  useEffect(() => {
    if (owner === null) return
    owners.set([...owners.get(), owner])
    return () => {
      const at = owners.get().indexOf(owner)
      owners.set(owners.get().filter((_, index) => index !== at))
    }
  }, [owner])
}

export const useOwnersInFront = (): readonly string[] => useStore(owners)
