import { useEffect, useEffectEvent } from 'react'

export function useMirror(source: object, first: unknown, second: unknown, open: () => void, change: () => void, third?: unknown): void {
  const opened = useEffectEvent(open)
  const changed = useEffectEvent(change)
  useEffect(() => opened(), [source])
  useEffect(() => changed(), [first, second, third])
}
