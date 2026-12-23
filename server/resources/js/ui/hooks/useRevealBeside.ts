import { useEffect, useRef } from 'react'

const BESIDE = 'nav, aside, [role="dialog"]'

export function useRevealBeside<T extends HTMLElement>(active: boolean) {
  const ref = useRef<T>(null)
  useEffect(() => {
    if (active && ref.current?.closest(BESIDE)) ref.current.scrollIntoView({ block: 'nearest' })
  }, [active])
  return ref
}
