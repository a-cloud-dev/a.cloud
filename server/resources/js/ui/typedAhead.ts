import { createStore } from '@/store'
import { later } from './timers'

const KEPT_FOR_MS = 1000
const ON_THE_WAY_MS = 100
const MODIFIERS: ReadonlySet<string> = new Set(['Shift', 'Control', 'Alt', 'Meta'])

type Led = { field: HTMLInputElement; from: number }
type Search = { led: Led | null; kept: number }
type Keeper = (letter: string) => void

export const sought = createStore('')

let search: Search | null = null
const openedSearch = (): Search | null => search

export function beginSeeking(isLed: boolean): void {
  const active = document.activeElement
  sought.set('')
  search = { led: isLed && active instanceof HTMLInputElement ? { field: active, from: active.selectionStart ?? active.value.length } : null, kept: 0 }
}

function intoField({ field, from }: Led, kept: number, letter: string): void {
  if (field !== document.activeElement) return
  const at = from + kept
  const caret = field.selectionStart ?? at
  const isUntouched = kept === 0 && caret === from
  field.setRangeText(letter, at, isUntouched ? (field.selectionEnd ?? at) : at, caret > at ? 'preserve' : 'end')
  field.dispatchEvent(new Event('input', { bubbles: true }))
}

function keep(opened: Search, letter: string): void {
  const { led, kept } = opened
  if (led) intoField(led, kept, letter)
  else sought.set(sought.get().slice(0, kept) + letter + sought.get().slice(kept))
  opened.kept += 1
}

export function lettersAfter(run: () => void): Keeper | null {
  search = null
  run()
  const opened = openedSearch()
  if (opened === null) return null
  const over = new AbortController()
  const { signal } = over
  const end = () => {
    over.abort()
    if (search === opened) search = null
  }
  const cancel = later(end, KEPT_FOR_MS)
  signal.addEventListener('abort', cancel)
  let isTyping = false
  const pressed = ({ key }: KeyboardEvent) => {
    if (MODIFIERS.has(key)) return
    if (key.length > 1) return end()
    if (!isTyping) later(end, ON_THE_WAY_MS)
    isTyping = true
  }
  document.addEventListener('keydown', pressed, { capture: true, signal })
  document.addEventListener('pointerdown', end, { capture: true, signal })
  return (letter) => {
    if (!signal.aborted && search === opened) keep(opened, letter)
  }
}
