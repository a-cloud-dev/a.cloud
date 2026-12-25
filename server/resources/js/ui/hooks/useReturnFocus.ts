import { useRef } from 'react'
import { openerOf } from '../dom/returnFocus'

const FALLBACK = 'main'

export function useReturnFocus(): { remember: () => void; restore: (event: Event) => void } {
  const previous = useRef<HTMLElement | null>(null)
  return {
    remember: () => {
      previous.current = openerOf(document.activeElement)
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
