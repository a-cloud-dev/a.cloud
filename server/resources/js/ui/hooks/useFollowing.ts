import { useEffect, useEffectEvent } from 'react'

type Follow = (address: () => string | undefined) => () => void

export function useFollowing(key: string | undefined, url: string | undefined, follow: Follow): void {
  const address = useEffectEvent(() => url)
  const start = useEffectEvent(follow)
  useEffect(() => (key === undefined ? undefined : start(() => address())), [key])
}
