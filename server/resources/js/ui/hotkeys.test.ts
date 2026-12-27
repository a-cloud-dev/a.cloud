import { expect, test } from 'vitest'
import { display, matches, type KeyPress } from './hotkeys'

type Modifiers = { metaKey?: boolean; ctrlKey?: boolean; altKey?: boolean; shiftKey?: boolean }

function press(key: string, modifiers: Modifiers = {}): KeyPress {
  return { key, metaKey: false, ctrlKey: false, altKey: false, ...modifiers }
}

test('mod matches command and control, a plain key matches only without modifiers', () => {
  expect(matches('mod+k', press('k', { metaKey: true }))).toBe(true)
  expect(matches('mod+k', press('K', { ctrlKey: true }))).toBe(true)
  expect(matches('mod+k', press('k'))).toBe(false)
  expect(matches('?', press('?', { shiftKey: true }))).toBe(true)
  expect(matches('?', press('?', { ctrlKey: true }))).toBe(false)
  expect(matches('g', press('g', { altKey: true }))).toBe(false)
})

test('enter with the command key tells shift apart and reads in words', () => {
  expect(matches('mod+enter', press('Enter', { ctrlKey: true, shiftKey: true }))).toBe(false)
  expect(matches('mod+shift+enter', press('Enter', { ctrlKey: true, shiftKey: true }))).toBe(true)
  expect(matches('mod+shift+enter', press('Enter', { ctrlKey: true }))).toBe(false)
  expect(display('mod+shift+enter', true)).toBe('⌘⇧↵')
  expect(display('mod+enter', false)).toBe('Ctrl+Enter')
})

test('undo and redo are told apart by shift, and plus is a key of its own', () => {
  expect(matches('mod+z', press('z', { metaKey: true }))).toBe(true)
  expect(matches('mod+z', press('Z', { metaKey: true, shiftKey: true }))).toBe(false)
  expect(matches('mod+shift+z', press('Z', { ctrlKey: true, shiftKey: true }))).toBe(true)
  expect(matches('+', press('+', { shiftKey: true }))).toBe(true)
  expect([display('+', false), display('mod+shift+z', false)]).toEqual(['+', 'Ctrl+Shift+Z'])
})

test('shortcuts read as symbols on a Mac and as words elsewhere', () => {
  expect(display('mod+k', true)).toBe('⌘K')
  expect(display('mod+k', false)).toBe('Ctrl+K')
  expect(display('g f', false)).toBe('G then F')
})

test('a capital letter and the small one are two keys', () => {
  expect(matches('A', press('A', { shiftKey: true }))).toBe(true)
  expect(matches('A', press('a'))).toBe(false)
  expect(matches('a', press('A', { shiftKey: true }))).toBe(false)
  expect(matches('a', press('A'))).toBe(true)
  expect(display('A', false)).toBe('Shift+A')
  expect(display('A', true)).toBe('⇧A')
  expect(display('a', false)).toBe('A')
})

test.each(['#', '!', '*', '[', ']', '_', '+'])('the sign %s is matched by what the layout types, however it is reached', (sign) => {
  expect(matches(sign, press(sign))).toBe(true)
  expect(matches(sign, press(sign, { shiftKey: true }))).toBe(true)
  expect(matches(sign, press(sign, { altKey: true }))).toBe(true)
  expect(matches(sign, press(sign, { altKey: true, ctrlKey: true }))).toBe(true)
  expect(matches(sign, press(sign, { ctrlKey: true }))).toBe(false)
  expect(matches(sign, press(sign, { metaKey: true }))).toBe(false)
})
