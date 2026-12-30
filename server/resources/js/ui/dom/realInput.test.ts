import { expect, test } from 'vitest'
import { createInputs } from './realInput'

const key = (code: string, more: Partial<{ key: string; repeat: boolean; isTrusted: boolean }> = {}) => ({ isTrusted: true, repeat: false, key: 'a', code, ...more })
const real = { isTrusted: true }

test('a key of a person counts, one made by a script, held down or without a letter does not', () => {
  const inputs = createInputs()
  inputs.keyDown(key('KeyA', { isTrusted: false }), null, 1)
  inputs.keyDown(key('KeyA', { repeat: true }), null, 2)
  for (const silent of ['Tab', 'Escape', 'ArrowDown', 'PageUp', 'Home', 'End', 'Shift', 'Unidentified', '']) inputs.keyDown(key(`Code${silent}`, { key: silent }), null, 3)
  expect(inputs.last()).toBeNull()
  inputs.keyDown(key('KeyB'), null, 4)
  expect(inputs.last()).toEqual({ down: 4, at: 4, target: null, typed: false })
})

test('a key still held counts from the moment it went down, never again before it is let go', () => {
  const inputs = createInputs()
  inputs.keyDown(key('Enter', { key: 'Enter' }), null, 10)
  inputs.keyDown(key('Enter', { key: 'Enter' }), null, 900)
  expect(inputs.last()?.down).toBe(10)
  inputs.keyUp({ code: 'Enter' })
  inputs.keyDown(key('Enter', { key: 'Enter' }), null, 950)
  expect(inputs.last()?.down).toBe(950)
})

test('a pointer counts when it is let go, from the moment it went down, and scrolling does not', () => {
  const inputs = createInputs()
  inputs.pointerDown(real, 10)
  expect(inputs.last()).toBeNull()
  inputs.pointerCancel()
  inputs.pointerUp(real, null, 20)
  expect(inputs.last()).toBeNull()
  inputs.pointerDown(real, 30)
  inputs.pointerUp(real, null, 700)
  expect(inputs.last()).toEqual({ down: 30, at: 700, target: null, typed: false })
})

test('everything a person touches is known as a stir, also what does not count', () => {
  const inputs = createInputs()
  expect(inputs.stirred()).toBe(-Infinity)
  inputs.keyDown(key('ArrowDown', { key: 'ArrowDown' }), null, 5)
  expect(inputs.stirred()).toBe(5)
  inputs.pointerDown(real, 9)
  expect(inputs.stirred()).toBe(9)
})
