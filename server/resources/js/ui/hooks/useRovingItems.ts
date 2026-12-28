import { useEffect, useLayoutEffect, type RefObject } from 'react'
import { amongAll } from '../keys'

const RIBBON_ITEMS = '[data-ribbon-item]:is(button):not(:disabled), [data-ribbon-item]:not(button) input:not(:disabled)'

const found = (root: HTMLElement, items: string) => [...root.querySelectorAll<HTMLElement>(items)]

const inside = (target: EventTarget | null, key: string): boolean => {
  if (!(target instanceof HTMLInputElement) || target.type === 'checkbox') return false
  const edge = key === 'ArrowLeft' ? 0 : target.value.length
  return target.selectionStart !== edge || target.selectionEnd !== edge
}

export function useRovingItems(rootRef: RefObject<HTMLElement | null>, wanted = RIBBON_ITEMS): void {
  useLayoutEffect(() => {
    const root = rootRef.current
    if (!root) return
    const items = found(root, wanted)
    const current = items.find((item) => item.tabIndex === 0) ?? items[0]
    items.forEach((item) => (item.tabIndex = item === current ? 0 : -1))
  })
  useEffect(() => {
    const root = rootRef.current
    if (!root) return
    const move = (event: KeyboardEvent) => {
      const items = found(root, wanted)
      const next = amongAll(items, items.findIndex((item) => item === event.target), event.key)
      if (!next || inside(event.target, event.key)) return
      event.preventDefault()
      next.focus()
    }
    const hold = (event: FocusEvent) => {
      const items = found(root, wanted)
      if (items.some((item) => item === event.target)) items.forEach((item) => (item.tabIndex = item === event.target ? 0 : -1))
    }
    const keep = (event: MouseEvent) => {
      if (event.target instanceof Element && event.target.closest('button')) event.preventDefault()
    }
    root.addEventListener('keydown', move)
    root.addEventListener('focusin', hold)
    root.addEventListener('mousedown', keep)
    return () => {
      root.removeEventListener('keydown', move)
      root.removeEventListener('focusin', hold)
      root.removeEventListener('mousedown', keep)
    }
  }, [rootRef, wanted])
}
