import { useEffect, useEffectEvent } from 'react'
import { tNow } from '@/i18n'
import { createStore, useStore } from '@/store'
import { later } from './timers'

export type Hotkey = { id: string; keys: string; label: string; group: string; run: (() => void) | null; global?: boolean; core?: boolean }

const HOLDS_LETTERS = '[data-typing-area], [role="combobox"], [role="listbox"], [role="menu"]'

function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false
  return target.isContentEditable || target.role === 'textbox' || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName) || target.closest(HOLDS_LETTERS) !== null
}

export function useHotkeys(handler: (event: KeyboardEvent) => void, enabled = true): void {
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

type KeyMap = Partial<Record<string, (event: KeyboardEvent) => void>>

export function useKeyMap(map: KeyMap, enabled = true): void {
  useHotkeys((event) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return
    const action = map[event.key]
    if (!action) return
    event.preventDefault()
    action(event)
  }, enabled)
}

const SEQUENCE_MS = 1200
const HELD_MS = 500
const MODIFIERS = new Set(['Shift', 'Control', 'Alt', 'Meta'])

const registry = createStore<readonly Hotkey[]>([])

export const useHotkeyList = (): readonly Hotkey[] => useStore(registry)

export function globalKeys(): string[] {
  return registry.get().flatMap(({ keys, global }) => (global && keys.startsWith('mod+') ? [keys.slice('mod+'.length)] : []))
}

export function runGlobalKey(key: string): void {
  registry.get().find((hotkey) => hotkey.global && hotkey.keys === `mod+${key}`)?.run?.()
}

export function coreKeys(): string[] {
  const parts = registry.get().flatMap(({ keys, core }) => (core && !keys.includes('mod+') ? keys.split(' ') : []))
  return [...new Set(parts)]
}

let begun = { key: '', at: 0 }

export function runCoreKey(key: string): void {
  const isSecond = performance.now() - begun.at <= SEQUENCE_MS
  const wanted = [`${begun.key} ${key}`, key].slice(isSecond ? 0 : 1)
  begun = { key, at: performance.now() }
  const found = wanted.flatMap((keys) => registry.get().filter((hotkey) => hotkey.core && hotkey.keys === keys))
  found[0]?.run?.()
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
  const parts = keys === '+' ? [keys] : keys.split('+')
  const key = parts.at(-1) ?? ''
  const wantsMod = parts.includes('mod')
  if (!wantsMod && SIGN.test(key)) return typesSign(key, event)
  if (!wantsMod && LETTER.test(key)) return typesLetter(key, event)
  const hasMod = event.metaKey || event.ctrlKey
  if (wantsMod !== hasMod || event.altKey) return false
  if ((key === 'enter' || key === 'z') && parts.includes('shift') !== (event.shiftKey ?? false)) return false
  return event.key.toLowerCase() === key.toLowerCase()
}

export function isPageKey(event: KeyPress): boolean {
  return registry.get().some((hotkey) => hotkey.global && matches(hotkey.keys, event))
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
  arrows: { mac: ' ← → ↑ ↓', other: '← → ↑ ↓' },
  delete: { mac: '⌫', other: 'Del' },
  up: { mac: '↑', other: '↑' },
  down: { mac: '↓', other: '↓' },
  left: { mac: '←', other: '←' },
  right: { mac: '→', other: '→' },
  tab: { mac: '⇥', other: 'Tab' },
  space: { mac: '␣', other: 'Space' },
}

function shownKey(part: string, mac: boolean): string {
  const named = NAMED_KEYS[part]
  if (named) return mac ? named.mac : named.other
  if (CAPITAL.test(part)) return mac ? `⇧${part}` : `Shift+${part}`
  return part.length === 1 || FUNCTION_KEY.test(part) ? part.toUpperCase() : part
}

const shownChord = (chord: string, mac: boolean) => (chord === '+' ? chord : chord.split('+').map((part) => shownKey(part, mac)).join(mac ? '' : '+'))

export const display = (keys: string, mac: boolean): string => keys.split(' ').map((chord) => shownChord(chord, mac)).reduce((first, second) => `${first} ${tNow('shell.hotkeys.then')} ${second}`)

export function useRegisterHotkeys(keys: readonly Hotkey[]): void {
  useEffect(() => {
    const ids = new Set(keys.map((key) => key.id))
    registry.set([...registry.get().filter((key) => !ids.has(key.id)), ...keys])
    return () => registry.set(registry.get().filter((key) => !ids.has(key.id)))
  }, [keys])
}

function answering(event: KeyboardEvent, pending: string | null, typing: boolean): Hotkey | undefined {
  const heard = registry.get().filter(({ global, run }) => run !== null && (global || !typing))
  const finished = heard.find((hotkey) => {
    const [first, second] = hotkey.keys.split(' ')
    return second !== undefined && pending === first && matches(second, event)
  })
  return finished ?? heard.find((hotkey) => !hotkey.keys.includes(' ') && matches(hotkey.keys, event))
}

type Waiting = { key: string; held: Hotkey | null }

const begins = (key: string) => registry.get().some(({ keys, run }) => run !== null && keys.includes(' ') && keys.split(' ')[0] === key)

export function useHotkeyDispatcher(): void {
  const dispatch = useEffectEvent((event: KeyboardEvent, waiting: Waiting | null): Waiting | null => {
    const typing = isTypingTarget(event.target)
    const found = answering(event, waiting?.key ?? null, typing)
    const isFinished = waiting !== null && found?.keys.includes(' ') === true
    if (!isFinished) waiting?.held?.run?.()
    if (found) event.preventDefault()
    const isPlain = !typing && !event.metaKey && !event.ctrlKey
    if (!isFinished && isPlain && begins(event.key)) return { key: event.key, held: found ?? null }
    found?.run?.()
    return null
  })
  useEffect(() => {
    let waiting: Waiting | null = null
    let cancel = (): void => undefined
    const listener = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing || event.repeat || MODIFIERS.has(event.key) || activates(event)) return
      cancel()
      waiting = dispatch(event, waiting)
      if (waiting === null) return
      const { held } = waiting
      const end = () => {
        waiting = null
        held?.run?.()
      }
      cancel = later(end, held ? HELD_MS : SEQUENCE_MS)
    }
    document.addEventListener('keydown', listener)
    return () => {
      cancel()
      document.removeEventListener('keydown', listener)
    }
  }, [])
}
