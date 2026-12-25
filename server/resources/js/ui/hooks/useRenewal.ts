import { useEffect, useEffectEvent } from 'react'
import { every } from '@/ui/timers'

export function useRenewal(target: unknown, ms: number, renew: () => void): void {
  const run = useEffectEvent(renew)
  useEffect(() => (target === undefined ? undefined : every(() => run(), ms)), [target, ms])
}
