import { act, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { later } from '../timers'
import { Select } from './Select'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let end = () => {}
beforeEach(() => vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => undefined, removeEventListener: () => undefined })))
afterEach(() => {
  end()
  vi.unstubAllGlobals()
})

const settle = () => act(() => new Promise<void>((done) => void later(done, 20)))
const press = async (target: Element | null | undefined, key: string) => {
  await act(async () => {
    if (target instanceof HTMLElement) target.focus()
    target?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }))
  })
  await settle()
}
const option = (name: string) => [...document.querySelectorAll('[role^="menuitem"]')].find((one) => one.textContent === name)

function Page({ onPick }: { onPick: () => void }) {
  const [value, setValue] = useState('low')
  const change = (next: string) => {
    setValue(next)
    onPick()
  }
  return (
    <main>
      <Select label="Priority" property value={value} onChange={change} options={['low', 'high'].map((name) => ({ value: name, label: name }))} />
      <textarea />
    </main>
  )
}

async function open(onPick: (container: HTMLElement) => void = () => undefined) {
  const container = document.body.appendChild(document.createElement('div'))
  const root = createRoot(container)
  end = () => {
    act(() => root.unmount())
    container.remove()
  }
  await act(async () => root.render(<Page onPick={() => onPick(container)} />))
  const button = container.querySelector('button')
  await press(button, 'Enter')
  expect(option('high')).toBeDefined()
  return { button, text: container.querySelector('textarea') }
}

test.each([
  ['a choice', () => press(option('high'), 'Enter')],
  ['Escape', () => press(option('high'), 'Escape')],
])('a closed choice gives the keyboard back to its button after %s', async (_, leave) => {
  const { button } = await open()
  await leave()
  expect(option('high')).toBeUndefined()
  expect(document.activeElement).toBe(button)
})

test('a choice that sends the keyboard into the text leaves it there', async () => {
  const { text } = await open((container) => container.querySelector('textarea')?.focus())
  await press(option('high'), 'Enter')
  expect(document.activeElement).toBe(text)
})
