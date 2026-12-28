import { useRef, type FocusEvent } from 'react'
import { giveFocus, lastingOpener, openerOf, rememberOpener } from '../dom/returnFocus'

type ReturnFocus = {
  onOpenAutoFocus: (event: Event) => void
  onFocusCapture: (event: FocusEvent<HTMLElement>) => void
  onCloseAutoFocus: (event: Event) => void
}

export function useReturnFocus(): ReturnFocus {
  const previous = useRef<HTMLElement | null>(null)
  return {
    onOpenAutoFocus: ({ target }) => {
      previous.current = openerOf(document.activeElement)
      if (target instanceof Element) rememberOpener(target, previous.current)
    },
    onFocusCapture: ({ currentTarget, relatedTarget }) => {
      const cameFromOutside = relatedTarget instanceof Element && !currentTarget.contains(relatedTarget)
      if (cameFromOutside) previous.current ??= openerOf(relatedTarget)
    },
    onCloseAutoFocus: (event) => {
      const wanted = previous.current
      previous.current = null
      const target = lastingOpener(wanted)
      if (!target) return
      event.preventDefault()
      giveFocus(target)
    },
  }
}
