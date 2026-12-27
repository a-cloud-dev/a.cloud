import { useLayoutEffect, type FocusEvent, type RefObject } from 'react'
import { openedByPress } from './dom/pressed'
import { openerBehind, openerOf, rememberOpener } from './dom/returnFocus'

export function useFocusBack(host: RefObject<HTMLElement | null>, takesFocus: boolean): (event: FocusEvent<HTMLElement>) => void {
  useLayoutEffect(() => {
    const shown = host.current
    if (!shown) return
    rememberOpener(shown, shown.contains(document.activeElement) ? null : openerOf(document.activeElement))
    if (takesFocus && openedByPress() && !shown.contains(document.activeElement)) shown.focus({ preventScroll: true })
    return () => {
      if (shown.contains(document.activeElement)) openerBehind(shown)?.focus()
    }
  }, [host, takesFocus])
  return ({ currentTarget, relatedTarget }) => {
    if (relatedTarget instanceof Element && !currentTarget.contains(relatedTarget)) rememberOpener(currentTarget, openerOf(relatedTarget))
  }
}
