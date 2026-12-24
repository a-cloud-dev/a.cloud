import { useEffect, useEffectEvent, useSyncExternalStore } from 'react'
import { later } from '../timers'
import { isTypingTarget } from './useHotkeys'

export type Hotkey = { id: string; keys: string; label: string; group: string; run: () => void; global?: boolean }

const SEQUENCE_MS = 1200

let registry: readonly Hotkey[] = []
const listeners = new Set<() => void>()

function publish(next: readonly Hotkey[]): void {
  registry = next
  listeners.forEach((listener) => listener())
}

export function useHotkeyList(): readonly Hotkey[] {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    () => registry,
    () => [],
  )
}

export function globalKeys(): string[] {
  return registry.flatMap(({ keys, global }) => (global && keys.startsWith('mod+') ? [keys.slice('mod+'.length)] : []))
}

export function runGlobalKey(key: string): void {
  registry.find((hotkey) => hotkey.global && hotkey.keys === `mod+${key}`)?.run()
}

export type KeyPress = Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey'> & Partial<Pick<KeyboardEvent, 'shiftKey'>>

const SIGN = /^[^a-z0-9]$/i
const LETTER = /^[a-z]$/i
const CAPITAL = /^[A-Z]$/
const FUNCTION_KEY = /^f\d+$/

const typesSign = (sign: string, event: KeyPress) => event.key === sign && !event.metaKey && (!event.ctrlKey || event.altKey)

function typesLetter(letter: string, event: KeyPress): boolean {
  if (event.metaKey || event.ctrlKey || event.altKey) return false
  if (CAPITAL.test(letter)) return event.key === letter && event.shiftKey === true
  return event.key.toLowerCase() === letter && event.shiftKey !== true
}

export function matches(keys: string, event: KeyPress): boolean {
  const parts = keys.split('+')
  const key = parts.at(-1) ?? ''
  const wantsMod = parts.includes('mod')
  if (!wantsMod && SIGN.test(key)) return typesSign(key, event)
  if (!wantsMod && LETTER.test(key)) return typesLetter(key, event)
  const hasMod = event.metaKey || event.ctrlKey
  if (wantsMod !== hasMod || event.altKey) return false
  if (key === 'enter' && parts.includes('shift') !== (event.shiftKey ?? false)) return false
  return event.key.toLowerCase() === key.toLowerCase()
}

export function isPageKey(event: KeyPress): boolean {
  return registry.some((hotkey) => hotkey.global && matches(hotkey.keys, event))
}

const ACTIVATED = 'button, a[href], summary, [role="button"], [role="link"], [role="menuitem"], [role="option"], [role="tab"]'

function activates(event: KeyboardEvent): boolean {
  return event.key === 'Enter' && event.target instanceof Element && event.target.closest(ACTIVATED) !== null
}

const NAMED_KEYS: Partial<Record<string, { mac: string; other: string }>> = {
  mod: { mac: '⌘', other: 'Ctrl' },
  shift: { mac: '⇧', other: 'Shift' },
  enter: { mac: '↵', other: 'Enter' },
  alt: { mac: '⌥', other: 'Alt' },
  escape: { mac: 'Esc', other: 'Esc' },
  delete: { mac: '⌫', other: 'Del' },
}

function shownKey(part: string, mac: boolean): string {
  const named = NAMED_KEYS[part]
  if (named) return mac ? named.mac : named.other
  if (CAPITAL.test(part)) return mac ? `⇧${part}` : `Shift+${part}`
  return part.length === 1 || FUNCTION_KEY.test(part) ? part.toUpperCase() : part
}

export function display(keys: string, mac: boolean): string {
  return keys
    .split(' ')
    .map((chord) => chord.split('+').map((part) => shownKey(part, mac)).join(mac ? '' : '+'))
    .join(' then ')
}

export function useRegisterHotkeys(keys: readonly Hotkey[]): void {
  useEffect(() => {
    const ids = new Set(keys.map((key) => key.id))
    publish([...registry.filter((key) => !ids.has(key.id)), ...keys])
    return () => publish(registry.filter((key) => !ids.has(key.id)))
  }, [keys])
}

function answering(event: KeyboardEvent, pending: string | null, typing: boolean): Hotkey | undefined {
  const heard = typing ? registry.filter((hotkey) => hotkey.global) : registry
  const finished = heard.find((hotkey) => {
    const [first, second] = hotkey.keys.split(' ')
    return second !== undefined && pending === first && matches(second, event)
  })
  return finished ?? heard.find((hotkey) => !hotkey.keys.includes(' ') && matches(hotkey.keys, event))
}

export function useHotkeyDispatcher(): void {
  const dispatch = useEffectEvent((event: KeyboardEvent, pending: string | null): string | null => {
    const typing = isTypingTarget(event.target)
    const found = answering(event, pending, typing)
    if (found) {
      event.preventDefault()
      found.run()
      return null
    }
    if (typing || event.metaKey || event.ctrlKey) return null
    const starts = registry.some((hotkey) => hotkey.keys.split(' ')[0] === event.key && hotkey.keys.includes(' '))
    return starts ? event.key : null
  })
  useEffect(() => {
    let pending: string | null = null
    let cancel = (): void => undefined
    const listener = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing || event.repeat || activates(event)) return
      pending = dispatch(event, pending)
      cancel()
      if (pending !== null) cancel = later(() => (pending = null), SEQUENCE_MS)
    }
    document.addEventListener('keydown', listener)
    return () => {
      cancel()
      document.removeEventListener('keydown', listener)
    }
  }, [])
}
