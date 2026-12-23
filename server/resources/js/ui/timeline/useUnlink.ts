import type { KeyboardEvent, PointerEvent } from 'react'
import { middle, near, type Joined } from './linkPaths'

export type Picked = { key: string; source: string; target: string; anchor: string; x: number; y: number }

type Props = {
  links: readonly Joined[]
  column: number
  picked: Picked | null
  setPicked: (picked: Picked | null) => void
  hovered: string | null
  setHovered: (key: string | null) => void
  focus: (target: string) => void
  onUnlink?: (from: string, to: string) => void
}

const free = (event: PointerEvent<HTMLElement>) => !(event.target instanceof Element && event.target.closest('[data-bar], [role="rowheader"], [data-unlink]'))

export function useUnlink({ links, column, picked, setPicked, hovered, setHovered, focus, onUnlink }: Props) {
  const under = (event: PointerEvent<HTMLElement>): { link: Joined; x: number; y: number } | null => {
    if (!onUnlink || !free(event)) return null
    const box = event.currentTarget.getBoundingClientRect()
    const x = event.clientX - box.left - column
    const y = event.clientY - box.top
    const link = x < 0 ? undefined : links.find((each) => near(each.points, x, y))
    return link ? { link, x, y } : null
  }

  const pick = (link: Joined, anchor: string, [x, y]: readonly [number, number]) => {
    setPicked({ key: link.key, source: link.source, target: link.target, anchor, x, y })
    focus('unlink')
  }

  const press = (event: PointerEvent<HTMLElement>) => {
    const hit = event.button === 0 ? under(event) : null
    if (!hit) return
    event.preventDefault()
    event.stopPropagation()
    pick(hit.link, hit.link.target, [hit.x, hit.y])
  }

  const hover = (event: PointerEvent<HTMLElement>) => {
    const key = event.pointerType === 'touch' || event.buttons !== 0 ? null : (under(event)?.link.key ?? null)
    if (key !== hovered) setHovered(key)
  }

  const of = (bar: string) => links.filter((link) => link.source === bar || link.target === bar)

  const open = (bar: string): boolean => {
    const [first] = of(bar).toSorted((a, b) => Number(b.target === bar) - Number(a.target === bar))
    if (!onUnlink || !first) return false
    pick(first, bar, middle(first.points))
    return true
  }

  const remove = () => {
    if (!picked) return
    setPicked(null)
    focus(`${picked.anchor}:bar`)
    onUnlink?.(picked.source, picked.target)
  }

  const onKey = (event: KeyboardEvent) => {
    if (!picked) return
    const turn = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : 0
    if (turn !== 0) {
      const all = of(picked.anchor)
      const next = all[(all.findIndex((link) => link.key === picked.key) + turn + all.length) % all.length]
      if (next) pick(next, picked.anchor, middle(next.points))
    } else if (event.key === 'Delete' || event.key === 'Backspace') remove()
    else if (event.key === 'Escape') {
      setPicked(null)
      focus(`${picked.anchor}:bar`)
    } else return
    event.preventDefault()
    event.stopPropagation()
  }

  return { press, hover, open, remove, onKey }
}
