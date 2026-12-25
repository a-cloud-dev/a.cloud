import { useEffect, useEffectEvent } from 'react'

export function useRevealLine(of: string, reveal: () => void): void {
  const run = useEffectEvent(reveal)
  useEffect(() => run(), [of])
}
