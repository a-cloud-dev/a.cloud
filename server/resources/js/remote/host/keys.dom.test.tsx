import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { useHotkeyDispatcher, useRegisterHotkeys, type Hotkey } from '@/ui/hooks/hotkeys'
import './richtext.tsx'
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

async function listen() {
  const root = createRoot(document.createElement('div'))
  await act(async () => root.render(<Shell />))
  stop = () => act(() => root.unmount())
}

async function page(keys: string) {
  await listen()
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

describe('one-letter keys of a page and its editors', () => {
  const doc = { type: 'doc', content: [{ type: 'paragraph' }] }

  test.each([
    ['a text that reports each change', ['change']],
    ['a text that is saved', ['save']],
  ])('%s keeps them from its tool bar', async (_name, events) => {
    await listen()
    const view = await draw([
      [2, 'Row', {}, [], [3, 4]],
      [3, 'Hotkey', { keys: 'e', label: 'Archive' }, ['press'], []],
      [4, 'RichText', { label: 'Message', value: doc, autoFocus: true }, events, []],
    ])
    await vi.waitFor(() => act(async () => expect(view.container.querySelector('[role="toolbar"] button')).not.toBeNull()), { timeout: 10_000 })
    const button = view.container.querySelector('[role="toolbar"] button')
    if (button) await press(button, 'e')
    expect(view.sent).not.toContainEqual(['press', null])

    await press(document.body, 'e')
    expect(view.sent).toContainEqual(['press', null])
  })
})
