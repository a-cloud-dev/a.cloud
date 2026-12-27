import { sideways, vertical } from './keys'

const STOP = ':scope > li > a, :scope > li > button'
const ALSO = 'a[href], button'

const across = (stops: readonly HTMLElement[]): number => stops.filter((stop) => stop.parentElement?.offsetTop === stops[0]?.parentElement?.offsetTop).length

function goal(stops: readonly HTMLElement[], from: number, key: string): HTMLElement | undefined {
  if (key === 'Home') return stops[0]
  if (key === 'End') return stops.at(-1)
  const step = sideways(key) + vertical(key) * across(stops)
  return step === 0 ? undefined : stops[from + step]
}

export function walkTiles(list: HTMLElement): () => void {
  let current: Element | undefined
  const settle = (held?: Element) => {
    const tiles = [...list.children]
    const kept = tiles.find((tile) => tile === (held ?? current)) ?? tiles.find((tile) => tile.querySelector(ALSO))
    current = kept
    for (const tile of tiles) for (const stop of tile.querySelectorAll<HTMLElement>(ALSO)) stop.tabIndex = tile === kept ? 0 : -1
  }
  const tileOf = (target: EventTarget | null) => [...list.children].find((tile) => target instanceof Node && tile.contains(target))
  const enter = ({ target }: FocusEvent) => settle(tileOf(target))
  const press = (event: KeyboardEvent) => {
    if (event.defaultPrevented || event.shiftKey || event.altKey || event.ctrlKey || event.metaKey) return
    const held = tileOf(event.target)
    const stops = [...list.querySelectorAll<HTMLElement>(STOP)]
    const from = stops.findIndex((stop) => stop.parentElement === held)
    const next = from < 0 ? undefined : goal(stops, from, event.key)
    if (!next) return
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
