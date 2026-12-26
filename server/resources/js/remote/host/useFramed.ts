import { useEffect, useState } from 'react'
import { frame } from '../../ui/timers'

export function useFramed(): (key: string, send: () => void) => void {
  const [framed] = useState(() => {
    const pending = new Map<string, () => void>()
    let cancel: (() => void) | null = null
    const flush = () => {
      cancel = null
      const due = [...pending.values()]
      pending.clear()
      due.forEach((send) => send())
    }
    return {
      later: (key: string, send: () => void) => {
        pending.set(key, send)
        cancel ??= frame(flush)
      },
      stop: () => {
        cancel?.()
        flush()
      },
    }
  })
  useEffect(() => () => framed.stop(), [framed])
  return framed.later
}
