import { useLayoutEffect, type RefObject } from 'react'

const WIDEST = 160

function evenOut(list: HTMLElement): void {
  const leads = [...list.querySelectorAll<HTMLElement>(':scope > li [data-lead]')]
  for (const lead of leads) lead.style.minWidth = ''
  const widest = Math.min(WIDEST, Math.max(0, ...leads.map((lead) => Math.ceil(lead.getBoundingClientRect().width))))
  for (const lead of leads) lead.style.minWidth = widest > 0 ? `${widest}px` : ''
  if (widest > 0) list.style.setProperty('--lead', `${widest}px`)
  else list.style.removeProperty('--lead')
}

export function useEvenLeads(listRef: RefObject<HTMLElement | null>): void {
  useLayoutEffect(() => {
    const list = listRef.current
    if (!list) return
    evenOut(list)
    const observer = new MutationObserver(() => evenOut(list))
    observer.observe(list, { childList: true, subtree: true, characterData: true })
    return () => observer.disconnect()
  }, [listRef])
}

function evenEnds(holder: HTMLElement): void {
  const rows = [...holder.querySelectorAll<HTMLElement>('li [data-ends]')].map((ends) => [...ends.querySelectorAll<HTMLElement>(':scope > * > *')])
  const places = Math.max(0, ...rows.map((row) => row.length))
  for (let place = 0; place < places; place += 1) {
    const column = rows.flatMap((row) => row[place] ?? [])
    for (const mark of column) mark.style.minWidth = ''
    const widest = Math.min(WIDEST, Math.max(0, ...column.map((mark) => Math.ceil(mark.getBoundingClientRect().width))))
    for (const mark of column) mark.style.minWidth = widest > 0 ? `${widest}px` : ''
  }
}

export function useEvenEnds(holderRef: RefObject<HTMLElement | null>, wanted: boolean): void {
  useLayoutEffect(() => {
    const holder = holderRef.current
    if (!holder || !wanted) return
    evenEnds(holder)
    const observer = new MutationObserver(() => evenEnds(holder))
    observer.observe(holder, { childList: true, subtree: true, characterData: true })
    const width = new ResizeObserver(() => evenEnds(holder))
    if (holder.parentElement) width.observe(holder.parentElement)
    return () => {
      observer.disconnect()
      width.disconnect()
    }
  }, [holderRef, wanted])
}
