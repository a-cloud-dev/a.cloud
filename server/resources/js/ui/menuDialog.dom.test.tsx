import { act, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test } from 'vitest'
import { Dialog } from './Dialog'
import { later } from './timers'
import { Menu, type MenuEntry } from './Menu'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let end = () => {}
afterEach(() => end())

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
      <Dialog open={open} onOpenChange={setOpen} title="Move the page" closeLabel="Close" />
    </main>
  )
}

test.each([
  ['a menu', false],
  ['a menu inside a menu', true],
])('a dialog opened from %s gives the keyboard back to the button of the menu', async (_, nested) => {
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
