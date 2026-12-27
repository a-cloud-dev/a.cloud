import { vertical } from './keys'

const STOP = '[data-row-stop], li[data-item][tabindex]'

function stopsOf(list: HTMLElement): HTMLElement[] {
  return [...list.querySelectorAll<HTMLElement>(STOP)].filter((stop) => stop.closest('[data-slot="list"]') === list)
}

function goal(stops: readonly HTMLElement[], from: number, { key }: KeyboardEvent): HTMLElement | undefined {
  if (key === 'Home') return stops[0]
  if (key === 'End') return stops.at(-1)
  const step = vertical(key)
  return step === 0 ? undefined : (stops[from + step] ?? stops[from])
}

export function walkRows(list: HTMLElement): () => void {
  let current: HTMLElement | undefined
  const settle = (row?: Element | null) => {
    const stops = stopsOf(list)
    const inRow = row && stops.find((stop) => row.contains(stop))
    const kept = current && stops.includes(current) ? current : undefined
    current = inRow ?? kept ?? stops.find((stop) => stop.getAttribute('aria-current') === 'true') ?? stops[0]
    for (const stop of stops) stop.tabIndex = stop === current ? 0 : -1
  }
  const enter = ({ target }: FocusEvent) => settle(target instanceof Element ? [...list.children].find((row) => row.contains(target)) : null)
  const press = (event: KeyboardEvent) => {
    if (event.shiftKey || event.altKey || event.ctrlKey || event.metaKey) return
    const stops = stopsOf(list)
    const next = goal(stops, stops.findIndex((stop) => stop === event.target), event)
    if (!next || !stops.some((stop) => stop === event.target)) return
    event.preventDefault()
    next.focus()
  }
  settle()
  const observer = new MutationObserver(() => settle())
  observer.observe(list, { childList: true, subtree: true })
  list.addEventListener('focusin', enter)
  list.addEventListener('keydown', press)
  return () => {
    observer.disconnect()
    list.removeEventListener('focusin', enter)
    list.removeEventListener('keydown', press)
  }
}
