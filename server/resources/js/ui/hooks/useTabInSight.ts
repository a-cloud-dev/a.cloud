import { useEffect, type RefObject } from 'react'

const FADED = 0.15

function bringIntoSight(list: HTMLElement): void {
  const tab = list.querySelector('[data-state="active"], [aria-current="page"]')?.getBoundingClientRect()
  if (!tab || list.scrollWidth <= list.clientWidth) return
  const box = list.getBoundingClientRect()
  const before = tab.left - box.left
  const after = tab.right - (box.right - box.width * FADED)
  if (before < 0) list.scrollLeft += before
  else if (after > 0) list.scrollLeft += Math.min(after, before)
}

export function useTabInSight(listRef: RefObject<HTMLElement | null>, told: string): void {
  useEffect(() => {
    const list = listRef.current
    if (!list) return
    bringIntoSight(list)
    const observer = new ResizeObserver(() => bringIntoSight(list))
    observer.observe(list)
    return () => observer.disconnect()
  }, [listRef, told])
}
