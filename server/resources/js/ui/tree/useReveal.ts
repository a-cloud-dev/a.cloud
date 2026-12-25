import { useEffect, useRef } from 'react'

export function useReveal<T extends HTMLElement>(active: boolean, onlyIn?: string) {
  const ref = useRef<T>(null)
  useEffect(() => {
    if (active && (onlyIn === undefined || ref.current?.closest(onlyIn))) ref.current?.scrollIntoView({ block: 'nearest' })
  }, [active, onlyIn])
  return ref
}
