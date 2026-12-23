import { useEffect, useEffectEvent } from 'react'

export function useWhileMounted(start: () => () => void): void {
  const begin = useEffectEvent(start)
  useEffect(() => begin(), [])
}
