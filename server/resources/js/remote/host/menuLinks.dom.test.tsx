import { act } from 'react'
import { router } from '@inertiajs/react'
import { afterEach, expect, test, vi } from 'vitest'
import { cleanup, click, draw } from './testing.dom.tsx'

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})

const items = [
  { id: 'berth', label: 'Berth', to: '/berths/4' },
  { id: 'map', label: 'Map', to: 'https://maps.example.org/' },
  { id: 'call', label: 'Call', to: 'tel:+4930' },
  { id: 'shut', label: 'Closed', to: '/closed', disabled: true },
  { id: 'drop', label: 'Delete' },
]
const entries = () => [...document.querySelectorAll('[role="menuitem"]')]

test('an entry of a menu that leads somewhere is a link and tells nothing, the others are told', async () => {
  const { container, sent } = await draw([[2, 'Menu', { label: 'More', items }, ['choose'], []]])
  const open = () => act(async () => void container.querySelector('button')?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))
  const visit = vi.spyOn(router, 'visit').mockImplementation(() => undefined)
  await open()

  expect(entries().map((entry) => [entry.tagName, entry.getAttribute('href'), entry.getAttribute('target')])).toEqual([
    ['A', '/apps/notes/berths/4', null],
    ['A', 'https://maps.example.org/', '_blank'],
    ['A', 'tel:+4930', null],
    ['DIV', null, null],
    ['DIV', null, null],
  ])
  await click(entries()[0])
  expect(visit).toHaveBeenCalledOnce()
  expect(sent).toEqual([])
  await open()
  await click(entries()[4])
  expect(sent).toEqual([['choose', 'drop']])
})
