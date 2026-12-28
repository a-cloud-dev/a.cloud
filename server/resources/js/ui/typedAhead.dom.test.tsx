import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { beginSeeking, lettersAfter, sought } from './typedAhead'

beforeEach(() => {
  vi.useFakeTimers()
  document.body.replaceChildren()
})
afterEach(() => vi.useRealTimers())

function opened(isLed = false) {
  const keeper = lettersAfter(() => beginSeeking(isLed))
  if (keeper === null) throw new Error('the search did not open')
  return (letters: string) => [...letters].forEach(keeper)
}
const press = (key: string) => document.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }))

test('letters on the way stand before those the person typed meanwhile', () => {
  const keep = opened()
  press('b')
  sought.set('bour')
  keep('har')
  expect(sought.get()).toBe('harbour')
})

test('a search begins empty', () => {
  sought.set('old')
  beginSeeking(false)
  expect(sought.get()).toBe('')
})

test('a key that opens no search keeps no letters', () => {
  expect(lettersAfter(() => undefined)).toBeNull()
})

test('after a second nothing is taken any more', () => {
  const keep = opened()
  keep('ha')
  vi.advanceTimersByTime(1000)
  keep('r')
  expect(sought.get()).toBe('ha')
})

test('once the person types in the search only what was on the way still comes', () => {
  const keep = opened()
  press('h')
  sought.set('h')
  vi.advanceTimersByTime(100)
  keep('x')
  expect(sought.get()).toBe('h')
})

test.each(['ArrowDown', 'Enter', 'Escape', 'Backspace'])('%s in the search ends it at once', (key) => {
  const keep = opened()
  press(key)
  keep('x')
  expect(sought.get()).toBe('')
})

test('a press with the mouse ends it at once', () => {
  const keep = opened()
  document.dispatchEvent(new Event('pointerdown'))
  keep('x')
  expect(sought.get()).toBe('')
})

test('a search opened anew takes nothing from the surface that opened the one before', () => {
  const keep = opened()
  beginSeeking(false)
  keep('x')
  expect(sought.get()).toBe('')
})

test('a page with a search of its own gets them into its field, in place of what was marked there, and no longer than that', () => {
  const field = document.createElement('input')
  field.value = 'old'
  document.body.append(field)
  field.focus()
  field.setSelectionRange(0, 3)
  const keep = opened(true)
  keep('har')
  expect(field.value).toBe('har')
  expect(sought.get()).toBe('')
  vi.advanceTimersByTime(1000)
  keep('bour')
  expect(field.value).toBe('har')
})
