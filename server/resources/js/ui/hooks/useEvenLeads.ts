import { useLayoutEffect, type RefObject } from 'react'

const WIDEST = 160

function evenOut(list: HTMLElement): void {
  const leads = [...list.querySelectorAll<HTMLElement>(':scope > li [data-lead]')]
  for (const lead of leads) lead.style.minWidth = ''
  const widest = Math.min(WIDEST, Math.max(0, ...leads.map((lead) => Math.ceil(lead.getBoundingClientRect().width))))
  for (const lead of leads) lead.style.minWidth = widest > 0 ? `${widest}px` : ''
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
