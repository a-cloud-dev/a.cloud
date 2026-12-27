import { useLayoutEffect, type FocusEvent, type RefObject } from 'react'
import { openerBehind, openerOf, rememberOpener } from './dom/returnFocus'

export function useFocusBack(host: RefObject<HTMLElement | null>): (event: FocusEvent<HTMLElement>) => void {
  useLayoutEffect(() => {
    const shown = host.current
    if (!shown) return
    rememberOpener(shown, shown.contains(document.activeElement) ? null : openerOf(document.activeElement))
    return () => {
      if (shown.contains(document.activeElement)) openerBehind(shown)?.focus()
    }
  }, [host])
  return ({ currentTarget, relatedTarget }) => {
    if (relatedTarget instanceof Element && !currentTarget.contains(relatedTarget)) rememberOpener(currentTarget, openerOf(relatedTarget))
  }
}
