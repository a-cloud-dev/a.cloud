import { useLayoutEffect, useReducer, useRef, type RefObject } from 'react'

type Goal = { key: string; from: Element | null; onceLost: boolean }

export type FocusKeys = { going: () => string | null; focus: (key: string) => void; follow: (key: string) => void; present: () => ReadonlySet<string> }

function show(target: HTMLElement): void {
  target.focus()
  target.scrollIntoView({ block: 'nearest', inline: 'nearest' })
}

export function useFocusKeys(holder: RefObject<HTMLElement | null>): FocusKeys {
  const goal = useRef<Goal | null>(null)
  const targets = () => [...(holder.current?.querySelectorAll<HTMLElement>('[data-focus]') ?? [])]
  const [, redraw] = useReducer((count: number) => count + 1, 0)
  const aim = (key: string, onceLost: boolean) => {
    goal.current = { key, from: document.activeElement, onceLost }
  }
  useLayoutEffect(() => {
    if (goal.current === null) return
    const { key, from, onceLost } = goal.current
    const isLost = document.activeElement === document.body
    if (!isLost && document.activeElement !== from) goal.current = null
    else if (isLost || !onceLost) {
      const target = targets().findLast((each) => each.dataset.focus === key)
      if (!target) return
      show(target)
      goal.current = null
    }
  })
  return {
    going: () => goal.current?.key ?? null,
    focus: (key) => {
      aim(key, false)
      redraw()
    },
    follow: (key) => aim(key, true),
    present: () => new Set(targets().flatMap((each) => each.dataset.focus ?? [])),
  }
}

export function focusFirst(selector: string): void {
  document.querySelector<HTMLElement>(selector)?.focus()
}

export function moveFocus(selector: string, delta: number): void {
  const items = [...document.querySelectorAll<HTMLElement>(selector)]
  const at = items.findIndex((item) => item === document.activeElement)
  const next = at === -1 ? items.at(delta < 0 ? -1 : 0) : items[Math.min(Math.max(at + delta, 0), items.length - 1)]
  next?.focus({ preventScroll: true })
  next?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
}
