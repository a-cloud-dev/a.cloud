import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { useHotkeyDispatcher, useRegisterHotkeys, type Hotkey } from '@/ui/hooks/hotkeys'
import { cleanup, draw } from './testing.dom.tsx'

const shell = vi.fn()
const KEPT: Hotkey[] = [
  { id: 'help', keys: '?', label: 'Help', group: 'x', run: shell },
  { id: 'ai', keys: 'g a', label: 'Ask', group: 'x', run: shell },
]

function Shell() {
  useHotkeyDispatcher()
  useRegisterHotkeys(KEPT)
  return null
}

let stop = () => {}

afterEach(() => {
  cleanup()
  stop()
  stop = () => {}
  shell.mockClear()
  document.body.replaceChildren()
})

async function page(keys: string) {
  const root = createRoot(document.createElement('div'))
  await act(async () => root.render(<Shell />))
  stop = () => act(() => root.unmount())
  return draw([
    [2, 'Row', {}, [], [3, 4]],
    [3, 'Hotkey', { keys, label: 'x' }, ['press'], []],
    [4, 'TextField', { label: 'Note', value: '' }, [], []],
  ])
}

const press = (on: Element, key: string, more: KeyboardEventInit = {}) => act(async () => void on.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...more })))

describe('signs and capital letters as keys of a page', () => {
  test.each([
    ['#', { shiftKey: true }],
    ['!', { shiftKey: true }],
    ['*', { shiftKey: true }],
    ['[', { altKey: true }],
    [']', { altKey: true, ctrlKey: true }],
    ['_', { shiftKey: true }],
    ['U', { shiftKey: true }],
  ])('%s presses, but not while typing and not the shell', async (key, held) => {
    const view = await page(key)
    const field = view.container.querySelector('input')
    if (field) await press(field, key, held)
    expect(view.sent).toEqual([])
    await press(document.body, key, held)

    expect(view.sent).toEqual([['press', null]])
    expect(shell).not.toHaveBeenCalled()
  })
})
