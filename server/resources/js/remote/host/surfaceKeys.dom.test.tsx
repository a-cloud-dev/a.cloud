import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { useRegisterHotkeys, type Hotkey } from '@/ui/hotkeys'
import { beginSeeking, sought } from '@/ui/typedAhead'
import { surfaceKeys } from './surfaceKeys.ts'

const help = vi.fn()
const KEYS: Hotkey[] = [
  { id: 'palette', keys: 'mod+k', label: 'Search', group: 'x', global: true, core: true, run: () => beginSeeking(false) },
  { id: 'save', keys: 'mod+s', label: 'Save', group: 'x', global: true, run: () => undefined },
  { id: 'help', keys: '?', label: 'Keys', group: 'x', core: true, run: help },
  { id: 'own', keys: 'x', label: 'Own', group: 'x', run: help },
]

function Page() {
  useRegisterHotkeys(KEYS)
  return null
}

const surface = (isFocused = true) => surfaceKeys({ byFrame: (run) => run() }, () => isFocused)

let root: Root

beforeEach(async () => {
  help.mockClear()
  sought.set('')
  root = createRoot(document.createElement('div'))
  await act(async () => root.render(<Page />))
})
afterEach(async () => {
  sought.set('')
  await act(async () => root.unmount())
})

test('letters after its own Ctrl+K reach the search', () => {
  const { shortcut, typed } = surface()
  shortcut('k')
  typed('h')
  typed('i')
  expect(sought.get()).toBe('hi')
})

test('letters out of turn change nothing', () => {
  const [asking, other] = [surface(), surface()]
  asking.typed('x')
  asking.shortcut('s')
  asking.typed('x')
  asking.shortcut('k')
  other.typed('x')
  expect(sought.get()).toBe('')
  beginSeeking(false)
  asking.typed('x')
  expect(sought.get()).toBe('')
})

test('a surface without the focus opens nothing and types nothing', () => {
  const { shortcut, coreKey, typed } = surface(false)
  sought.set('mine')
  shortcut('k')
  typed('x')
  coreKey('?')
  expect(sought.get()).toBe('mine')
  expect(help).not.toHaveBeenCalled()
})

test('with the focus the keys of a.cloud are heard, those of the page are not', () => {
  const { coreKey } = surface()
  coreKey('x')
  expect(help).not.toHaveBeenCalled()
  coreKey('?')
  expect(help).toHaveBeenCalledOnce()
})
