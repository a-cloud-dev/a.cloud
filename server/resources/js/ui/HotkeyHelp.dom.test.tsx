import { act, createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test, vi } from 'vitest'
import { HotkeyHelp } from './HotkeyHelp'
import { useHotkeyDispatcher, useRegisterHotkeys, type Hotkey } from './hotkeys'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const next = vi.fn()

const KEYS: Hotkey[] = [
  { id: 'j', keys: 'j', label: 'Next period', group: 'Calendar', run: next },
  { id: 'n', keys: 'n', label: 'Next period', group: 'Calendar', run: next },
  { id: 'told', keys: 'delete', label: 'Delete the focused entry', group: 'Calendar', run: null },
]

function Page() {
  useRegisterHotkeys(KEYS)
  useHotkeyDispatcher()
  return createElement(HotkeyHelp, { onClose: vi.fn() })
}

test('two keys that do the same share a row, and a key that is only told runs nothing', async () => {
  const root = createRoot(document.body.appendChild(document.createElement('div')))
  await act(async () => root.render(createElement(Page)))

  const rows = [...document.querySelectorAll('section[aria-label="Calendar"] li')].map((row) => [...row.querySelectorAll('kbd')].map((key) => key.textContent))
  expect(rows).toEqual([['J', 'N'], ['Del']])

  const pressed = new KeyboardEvent('keydown', { key: 'Delete', bubbles: true, cancelable: true })
  document.dispatchEvent(pressed)
  expect([pressed.defaultPrevented, next.mock.calls.length]).toEqual([false, 0])
  await act(() => root.unmount())
})
