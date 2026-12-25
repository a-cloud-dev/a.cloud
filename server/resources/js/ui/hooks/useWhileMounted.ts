import { useEffect, useEffectEvent } from 'react'

type Start<T> = (tell: (value: T) => void) => () => void

export function useWhileMounted<T = void>(start: Start<T>, heard?: (value: T) => void, key = ''): void {
  const run = useEffectEvent(start)
  const tell = useEffectEvent((value: T) => heard?.(value))
  useEffect(() => run((value) => tell(value)), [key])
}
