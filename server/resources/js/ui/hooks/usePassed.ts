import { useEffect, useState, type RefObject } from 'react'

export function usePassed(ref: RefObject<HTMLElement | null>): boolean {
  const [passed, setPassed] = useState(false)
  useEffect(() => {
    const element = ref.current
    if (!element || typeof IntersectionObserver === 'undefined') return
    const observer = new IntersectionObserver((entries) => {
      const last = entries.at(-1)
      if (last) setPassed(!last.isIntersecting && last.boundingClientRect.height > 0 && last.boundingClientRect.top < window.innerHeight / 2)
    })
    observer.observe(element)
    return () => observer.disconnect()
  }, [ref])
  return passed
}
