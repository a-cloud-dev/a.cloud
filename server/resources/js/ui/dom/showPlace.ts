import { frame } from '../timers'

const SCROLLS = /auto|scroll/
const JUST_NOW_MS = 400

let scrolledAt = -Infinity

if (typeof document !== 'undefined')
  for (const name of ['wheel', 'touchmove']) document.addEventListener(name, () => void (scrolledAt = performance.now()), { capture: true, passive: true })

export function scrollerOf(element: HTMLElement): HTMLElement | null {
  const above = element.parentElement
  return above === null || SCROLLS.test(getComputedStyle(above).overflowY) ? above : scrollerOf(above)
}

function lineOf(text: HTMLElement): Element {
  const at = getSelection()?.anchorNode
  const line = at instanceof Element ? at : at?.parentElement
  return line && text.contains(line) ? line : text
}

export function showPlace(text: HTMLElement): void {
  frame(() =>
    frame(() => {
      if (!text.isConnected || !text.contains(document.activeElement) || performance.now() - scrolledAt < JUST_NOW_MS) return
      const field = text.closest<HTMLElement>('[data-slot="frame"], [data-typing-area]')
      const room = field && scrollerOf(field)
      const shown = field && room && field.offsetHeight <= room.clientHeight ? field : lineOf(text)
      shown.scrollIntoView({ block: 'nearest' })
    }),
  )
}
