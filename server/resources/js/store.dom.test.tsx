import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test, vi } from 'vitest'
import { createSignal, createStore, useStore } from './store'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

test('a component draws the value of a store again when it changes', () => {
  const store = createStore('first')
  const Shown = () => <output>{useStore(store)}</output>
  const container = document.createElement('div')
  const root = createRoot(container)
  act(() => root.render(<Shown />))
  expect(container.textContent).toBe('first')
  act(() => store.set('second'))
  expect(container.textContent).toBe('second')
  act(() => root.unmount())
})

test('the same value is not told again, and who stopped listening hears nothing', () => {
  const store = createStore(1)
  const [stays, leaves] = [vi.fn(), vi.fn()]
  store.subscribe(stays)
  store.subscribe(leaves)()
  store.set(1)
  expect(stays).not.toHaveBeenCalled()
  store.set(2)
  expect(stays).toHaveBeenCalledTimes(1)
  expect(leaves).not.toHaveBeenCalled()
})

test('a signal is told every time', () => {
  const signal = createSignal()
  const heard = vi.fn()
  signal.subscribe(heard)
  signal.tell()
  signal.tell()
  expect(heard).toHaveBeenCalledTimes(2)
})
