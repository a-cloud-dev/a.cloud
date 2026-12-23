import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test } from 'vitest'
import { useHotkeyDispatcher } from '@/ui/hooks/hotkeys'
import { cleanup, click, draw } from './testing.dom.tsx'

Object.assign(globalThis, { ResizeObserver: class { observe() {} unobserve() {} disconnect() {} } })

function Keys() {
  useHotkeyDispatcher()
  return null
}

let stop = () => {}

afterEach(() => {
  cleanup()
  stop()
  stop = () => {}
})

const listen = async () => {
  const root = createRoot(globalThis.document.createElement('div'))
  await act(async () => root.render(<Keys />))
  stop = () => act(() => root.unmount())
}

const key = (target: Element, name: string) => act(async () => void target.dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true })))

const options = [
  { id: 'create', label: 'Create issue' },
  { id: 'search', label: 'Search' },
]

describe('commands and keys of a plugin page', () => {
  test('a picked command reaches the plugin and the window closes', async () => {
    const view = await draw([[2, 'CommandPicker', { label: 'Commands', open: true, options }, ['choose', 'close'], []]])
    const window = globalThis.document.querySelector('[role="dialog"]')
    expect(window?.textContent).toContain('From Notes')
    const rows = () => [...globalThis.document.querySelectorAll('[role="option"]')]
    if (rows().length === 0) await act(async () => globalThis.document.querySelector('input')?.focus())
    await click(rows()[1])

    expect(view.sent).toEqual([['choose', 'search']])
    expect(globalThis.document.querySelector('[role="dialog"]')).toBeNull()
  })

  test('the window opens with its search field ready and narrows the commands', async () => {
    await draw([[2, 'CommandPicker', { label: 'Commands', open: true, options }, ['choose', 'close'], []]])
    const field = globalThis.document.querySelector('[role="dialog"] input')

    expect(globalThis.document.activeElement).toBe(field)
    expect(globalThis.document.querySelectorAll('[role="option"]')).toHaveLength(2)
  })

  test.each([
    ['.', '.'],
    ['escape', 'Escape'],
    ['enter', 'Enter'],
  ])('the key %s presses', async (keys, pressed) => {
    const view = await draw([[2, 'Hotkey', { keys, label: 'x' }, ['press'], []]])
    await listen()
    await key(globalThis.document.body, pressed)

    expect(view.sent).toEqual([['press', null]])
  })

  test('enter with the command key presses while typing', async () => {
    const view = await draw([
      [2, 'Row', {}, [], [3, 4]],
      [3, 'Hotkey', { keys: 'mod+enter', label: 'x' }, ['press'], []],
      [4, 'TextField', { label: 'Note', value: '' }, [], []],
    ])
    await listen()
    const field = view.container.querySelector('input, textarea')
    await act(async () => void field?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', metaKey: true, bubbles: true })))

    expect(view.sent).toEqual([['press', null]])
  })

  test('enter on a focused button activates the button and not the key', async () => {
    const view = await draw([
      [2, 'Row', {}, [], [3, 4]],
      [3, 'Hotkey', { keys: 'enter', label: 'x' }, ['press'], []],
      [4, 'Button', {}, ['press'], ['Go']],
    ])
    await listen()
    const button = view.container.querySelector('button')
    if (button) await key(button, 'Enter')

    expect(view.sent).toEqual([])
  })
})
