import { createStore } from '@/store'

export const sought = createStore('')

type Led = { field: HTMLInputElement; from: number }

let led: Led | null = null
let kept = 0

export function beginSeeking(isLed: boolean): void {
  const active = document.activeElement
  sought.set('')
  kept = 0
  led = isLed && active instanceof HTMLInputElement ? { field: active, from: active.selectionStart ?? active.value.length } : null
}

function intoField({ field, from }: Led, letter: string): void {
  if (field !== document.activeElement) return
  const at = from + kept
  const caret = field.selectionStart ?? at
  const isUntouched = kept === 0 && caret === from
  field.setRangeText(letter, at, isUntouched ? (field.selectionEnd ?? at) : at, caret > at ? 'preserve' : 'end')
  field.dispatchEvent(new Event('input', { bubbles: true }))
}

export function typeAhead(letter: string): void {
  if (led) intoField(led, letter)
  else sought.set(sought.get().slice(0, kept) + letter + sought.get().slice(kept))
  kept += 1
}
