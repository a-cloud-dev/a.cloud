import { moveFocus } from '../focus'
import { useKeyMap } from '../hotkeys'

export const LIST_ROW = '[data-row]'

export function useListKeys(searchSelector?: string, rows = LIST_ROW): void {
  useKeyMap({
    j: () => moveFocus(rows, 1),
    k: () => moveFocus(rows, -1),
    Enter: () => {
      const active = document.activeElement
      if (active instanceof HTMLElement && active.matches(rows)) active.click()
    },
    Escape: () => {
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur()
    },
    '/': () => void (searchSelector ? document.querySelector<HTMLElement>(searchSelector)?.focus() : undefined),
  })
}

export function openRow(event: { currentTarget: HTMLElement; target: EventTarget }, open: () => void): void {
  const target = event.target
  if (!(target instanceof HTMLElement) || !event.currentTarget.contains(target)) return
  if (target.closest('button, a, [role=switch], [role=menuitem]')) return
  open()
}
