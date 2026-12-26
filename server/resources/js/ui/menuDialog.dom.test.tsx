import { act, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { Dialog } from './Dialog'
import { later } from './timers'
import { Menu, type MenuEntry } from './Menu'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let end = () => {}
const phone = (matches: boolean) => vi.stubGlobal('matchMedia', () => ({ matches, addEventListener: () => undefined, removeEventListener: () => undefined }))
beforeEach(() => phone(false))
afterEach(() => {
  end()
  vi.unstubAllGlobals()
})

const settle = () => act(() => new Promise<void>((done) => void later(done, 20)))
const item = (name: string) => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((one) => one.textContent === name)
const press = async (target: HTMLElement | undefined, key: string) => {
  await act(async () => {
    target?.focus()
    target?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }))
  })
  await settle()
}

function Page({ nested }: { nested: boolean }) {
  const [open, setOpen] = useState(false)
  const move: MenuEntry = { id: 'move', label: 'Move', onSelect: () => setOpen(true) }
  return (
    <main tabIndex={-1}>
      <Menu trigger={<button>More</button>} entries={nested ? [{ id: 'page', label: 'Page', submenu: [move] }] : [move]} />
      <Dialog open={open} onClose={() => setOpen(false)} title="Move the page" cross="close" />
    </main>
  )
}

test.each([
  ['a menu', false, false],
  ['a menu inside a menu', true, false],
  ['a menu inside a menu on a phone', true, true],
])('a dialog opened from %s gives the keyboard back to the button of the menu', async (_, nested, small) => {
  phone(small)
  const container = document.body.appendChild(document.createElement('div'))
  const root = createRoot(container)
  end = () => {
    act(() => root.unmount())
    container.remove()
  }
  await act(async () => root.render(<Page nested={nested} />))
  const more = container.querySelector('button') ?? undefined

  await press(more, 'Enter')
  if (nested) await press(item('Page'), 'ArrowRight')
  await press(item('Move'), 'Enter')
  expect(document.querySelector('[role="dialog"]')?.contains(document.activeElement)).toBe(true)
  await press(document.querySelector<HTMLElement>('[role="dialog"]') ?? undefined, 'Escape')

  expect(document.querySelector('[role="dialog"]')).toBeNull()
  expect(document.activeElement).toBe(more)
})

test.each([
  ['the arrow keys', 'ArrowRight', 'ArrowLeft'],
  ['Enter', 'Enter', 'Enter'],
])('on a phone a menu inside a menu takes its place and leads back by %s', async (_, into, back) => {
  phone(true)
  const container = document.body.appendChild(document.createElement('div'))
  const root = createRoot(container)
  end = () => {
    act(() => root.unmount())
    container.remove()
  }
  await act(async () => root.render(<Page nested />))
  await press(container.querySelector('button') ?? undefined, 'Enter')
  expect(item('Page')?.getAttribute('aria-expanded')).toBe('false')

  await press(item('Page'), into)
  expect(document.querySelectorAll('[role="menu"]')).toHaveLength(1)
  expect([item('Page')?.getAttribute('aria-expanded'), item('Move') !== undefined, document.activeElement === item('Page')]).toEqual(['true', true, true])

  await press(item('Page'), back)
  expect([item('Page')?.getAttribute('aria-expanded'), item('Move'), document.activeElement === item('Page')]).toEqual(['false', undefined, true])
})
