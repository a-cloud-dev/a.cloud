import { useRef } from 'react'

const FALLBACK = 'main'

export function useReturnFocus(): { remember: () => void; restore: (event: Event) => void } {
  const previous = useRef<HTMLElement | null>(null)
  return {
    remember: () => {
      previous.current = document.activeElement instanceof HTMLElement && document.activeElement !== document.body ? document.activeElement : null
    },
    restore: (event: Event) => {
      const wanted = previous.current
      previous.current = null
      const target = wanted?.isConnected ? wanted : wanted ? document.querySelector<HTMLElement>(FALLBACK) : null
      if (!target) return
      event.preventDefault()
      target.focus()
    },
  }
}
