import { useEffect, useEffectEvent, useState } from 'react'

export type Answer<T> = { value: T | null; failed: boolean; replace: (next: () => Promise<T>) => void }

type Kept<T> = { key: string; value: T | null; failed: boolean }

export function useAnswer<T>(key: string, load: () => Promise<T>): Answer<T> {
  const [kept, setKept] = useState<Kept<T> | null>(null)
  const current = kept?.key === key ? kept : null
  const ask = useEffectEvent(load)
  useEffect(() => {
    let isCurrent = true
    ask().then(
      (value) => isCurrent && setKept({ key, value, failed: false }),
      () => isCurrent && setKept({ key, value: null, failed: true }),
    )
    return () => {
      isCurrent = false
    }
  }, [key])
  const replace = (next: () => Promise<T>) =>
    void next().then(
      (value) => setKept({ key, value, failed: false }),
      () => setKept((before) => ({ key, value: before?.key === key ? before.value : null, failed: true })),
    )
  return { value: current?.value ?? null, failed: current?.failed ?? false, replace }
}
