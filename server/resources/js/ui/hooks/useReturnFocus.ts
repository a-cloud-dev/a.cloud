import { useRef, type FocusEvent } from 'react'
import { openerOf } from '../dom/returnFocus'

const FALLBACK = 'main'

type ReturnFocus = {
  onOpenAutoFocus: () => void
  onFocusCapture: (event: FocusEvent<HTMLElement>) => void
  onCloseAutoFocus: (event: Event) => void
}

export function useReturnFocus(): ReturnFocus {
  const previous = useRef<HTMLElement | null>(null)
  return {
    onOpenAutoFocus: () => {
      previous.current = openerOf(document.activeElement)
    },
    onFocusCapture: ({ currentTarget, relatedTarget }) => {
      const cameFromOutside = relatedTarget instanceof Element && !currentTarget.contains(relatedTarget)
      if (cameFromOutside) previous.current ??= openerOf(relatedTarget)
    },
    onCloseAutoFocus: (event) => {
      const wanted = previous.current
      previous.current = null
      const target = wanted?.isConnected ? wanted : wanted ? document.querySelector<HTMLElement>(FALLBACK) : null
      if (!target) return
      event.preventDefault()
      target.focus()
    },
  }
}
