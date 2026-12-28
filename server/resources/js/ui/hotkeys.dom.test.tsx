import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { loadLocale, setLocale } from '@/i18n'
import { display, useHotkeyDispatcher, useRegisterHotkeys, type Hotkey } from './hotkeys'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const compose = vi.fn()
const contacts = vi.fn()
const save = vi.fn()
const goTo = vi.fn()
const HELD_MS = 500
const KEYS: Hotkey[] = [
  { id: 'compose', keys: 'c', label: 'Write', group: 'x', run: compose },
  { id: 'contacts', keys: 'g c', label: 'Contacts', group: 'x', run: contacts },
  { id: 'home', keys: 'h h', label: 'Home', group: 'x', run: contacts },
  { id: 'goTo', keys: 'h', label: 'Go to a date', group: 'x', run: goTo },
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
  vi.useRealTimers()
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

  test('a single key that also begins a sequence waits for the second key', async () => {
    vi.useFakeTimers()
    await start()
    await press(document.body, 'h')
    expect(goTo).not.toHaveBeenCalled()
    await press(document.body, 'h')
    await act(async () => vi.advanceTimersByTime(5000))
    expect(contacts).toHaveBeenCalledOnce()
    expect(goTo).not.toHaveBeenCalled()
  })

  test('alone it runs after a short moment, and before a key that does not finish the sequence', async () => {
    vi.useFakeTimers()
    await start()
    await press(document.body, 'h')
    await act(async () => vi.advanceTimersByTime(HELD_MS))
    expect(goTo).toHaveBeenCalledOnce()

    await press(document.body, 'h')
    await press(document.body, 'c')
    expect(goTo).toHaveBeenCalledTimes(2)
    expect(compose).toHaveBeenCalledOnce()
    expect(goTo.mock.invocationCallOrder[1]).toBeLessThan(compose.mock.invocationCallOrder[0] ?? 0)
    await act(async () => vi.advanceTimersByTime(5000))
    expect(goTo).toHaveBeenCalledTimes(2)
  })

  test('typing in a field, a click or a held modifier does not lose the waiting key', async () => {
    vi.useFakeTimers()
    await start('<input />')
    await press(document.body, 'h')
    await press(document.querySelector('input'), 'c')
    expect(goTo).toHaveBeenCalledOnce()
    expect(compose).not.toHaveBeenCalled()

    await press(document.body, 'h')
    await press(document.body, 'Shift', { shiftKey: true })
    await act(async () => vi.advanceTimersByTime(HELD_MS))
    expect(goTo).toHaveBeenCalledTimes(2)
  })
})

test('two keys one after the other are joined in the language of the person', async () => {
  expect(display('g f', false)).toBe('G then F')
  setLocale('de')
  await loadLocale('de')
  expect(display('g f', false)).toBe('G dann F')
  setLocale('en')
})
