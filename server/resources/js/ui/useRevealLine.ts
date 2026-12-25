import { useEffect, useEffectEvent } from 'react'

export function useRevealLine(of: number | null, reveal: () => void): void {
  const run = useEffectEvent(reveal)
  useEffect(() => run(), [of])
}
