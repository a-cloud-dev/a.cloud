import { useEffect, useRef } from 'react'
import { ASK_AGAIN_MS } from '../limits.ts'

type Grant = { give: () => void; take: () => boolean }

export function useGrant(): Grant {
  const given = useRef<number | null>(null)
  useEffect(() => {
    const hidden = () => {
      if (document.hidden) given.current = null
    }
    document.addEventListener('visibilitychange', hidden)
    return () => document.removeEventListener('visibilitychange', hidden)
  }, [])
  return {
    give: () => {
      given.current = performance.now()
    },
    take: () => {
      const at = given.current
      given.current = null
      return at !== null && performance.now() - at <= ASK_AGAIN_MS
    },
  }
}
