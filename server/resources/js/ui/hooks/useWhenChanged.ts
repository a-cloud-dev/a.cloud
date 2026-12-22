import { useEffect, useEffectEvent } from 'react'

export function useWhenChanged<T>(value: T, run: (value: T) => void): void {
  const fire = useEffectEvent(run)
  useEffect(() => fire(value), [value])
}
