import { useEffect, useEffectEvent } from 'react'

export type HotkeyEvent = KeyboardEvent

const HOLDS_LETTERS = '[data-typing-area], [role="combobox"], [role="listbox"], [role="menu"]'

export function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false
  return target.isContentEditable || target.role === 'textbox' || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName) || target.closest(HOLDS_LETTERS) !== null
}

export function useHotkeys(handler: (event: HotkeyEvent) => void, enabled = true): void {
  const onKey = useEffectEvent(handler)
  useEffect(() => {
    if (!enabled) return
    const listener = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing) return
      if (isTypingTarget(event.target)) return
      onKey(event)
    }
    document.addEventListener('keydown', listener)
    return () => document.removeEventListener('keydown', listener)
  }, [enabled])
}

export type KeyMap = Partial<Record<string, (event: HotkeyEvent) => void>>

export function useKeyMap(map: KeyMap, enabled = true): void {
  useHotkeys((event) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return
    const action = map[event.key]
    if (!action) return
    event.preventDefault()
    action(event)
  }, enabled)
}

export function focusFirst(selector: string): boolean {
  const target = document.querySelector<HTMLElement>(selector)
  if (!target) return false
  target.focus()
  return true
}

export function moveFocus(selector: string, delta: number, fromSelector: string | null = null): HTMLElement | null {
  const items = [...document.querySelectorAll<HTMLElement>(selector)]
  if (items.length === 0) return null
  const active = document.activeElement
  const from = fromSelector === null ? null : document.querySelector<HTMLElement>(fromSelector)
  const current = active instanceof HTMLElement && items.includes(active) ? active : from
  const at = current ? items.indexOf(current) : -1
  const next = at === -1 ? items[delta < 0 ? items.length - 1 : 0] : items[Math.min(Math.max(at + delta, 0), items.length - 1)]
  if (!next) return null
  next.focus({ preventScroll: true })
  next.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  return next
}
