import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { useHotkeyDispatcher, useRegisterHotkeys, type Hotkey } from './hotkeys'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const compose = vi.fn()
const contacts = vi.fn()
const save = vi.fn()
const KEYS: Hotkey[] = [
  { id: 'compose', keys: 'c', label: 'Write', group: 'x', run: compose },
  { id: 'contacts', keys: 'g c', label: 'Contacts', group: 'x', run: contacts },
  { id: 'save', keys: 'mod+s', label: 'Save', group: 'x', run: save, global: true },
]

function Shell() {
  useHotkeyDispatcher()
  useRegisterHotkeys(KEYS)
  return null
}

let stop = () => {}

afterEach(() => {
  stop()
  document.body.replaceChildren()
  vi.clearAllMocks()
})

async function start(html = '') {
  document.body.innerHTML = html
  const root = createRoot(document.createElement('div'))
  await act(async () => root.render(<Shell />))
  stop = () => act(() => root.unmount())
}

const press = (on: Element | null, key: string, more: KeyboardEventInit = {}) => act(async () => void on?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...more })))

describe('keys of the shell and of pages', () => {
  test('a waiting sequence wins over a single key with its last letter', async () => {
    await start()
    await press(document.body, 'g')
    await press(document.body, 'c')
    expect(contacts).toHaveBeenCalledOnce()
    expect(compose).not.toHaveBeenCalled()

    await press(document.body, 'c')
    expect(compose).toHaveBeenCalledOnce()
  })

  test.each([
    ['the tool bar of an editor', '<div data-typing-area><div role="toolbar"><button>Bold</button></div></div>', 'button'],
    ['a choice field', '<button role="combobox">Sans</button>', 'button'],
    ['an open menu', '<div role="menu"><div role="menuitem" tabindex="0">Heading</div></div>', '[role="menuitem"]'],
  ])('a one-letter key does nothing in %s', async (_name, html, selector) => {
    await start(html)
    const held = document.querySelector(selector)
    await press(held, 'c')
    await press(held, 'g')
    await press(held, 'c')
    expect(compose).not.toHaveBeenCalled()
    expect(contacts).not.toHaveBeenCalled()

    await press(held, 's', { ctrlKey: true })
    expect(save).toHaveBeenCalledOnce()
  })
})
