import { useEffect, useEffectEvent } from 'react'

type Follow<T> = (address: () => T) => () => void

export function useFollowing<T>(key: string | undefined, target: T, follow: Follow<T>): void {
  const address = useEffectEvent(() => target)
  const start = useEffectEvent(follow)
  useEffect(() => (key === undefined ? undefined : start(() => address())), [key])
}
