import { useEffect } from 'react'

export function useRevealEntry(id: number | null): void {
  useEffect(() => {
    if (id !== null) document.getElementById(`entry-${id}`)?.scrollIntoView({ block: 'nearest' })
  }, [id])
}
