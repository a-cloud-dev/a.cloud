import { act, type ReactNode } from 'react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: ({ title }: { title: string; children?: ReactNode }) => <span data-testid="tab">{title}</span> }))

afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

const phone = (narrow: boolean) => vi.stubGlobal('matchMedia', (query: string) => ({ matches: narrow, media: query, addEventListener: () => undefined, removeEventListener: () => undefined }))

const actions = [
  { id: 'up', label: 'Move up', icon: 'note' },
  { id: 'remove', label: 'Remove', icon: 'trash', danger: true },
]
const row = (list = actions): WireNode => [2, 'ListItem', { title: 'Print the plans', actions: list }, ['action'], []]
const button = (label: string) => document.querySelector(`button[aria-label="${label}"]`)
const press = (target: Element) =>
  act(async () => void target.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))

describe('a row of a list on a phone', () => {
  test('a row that can be moved has one menu with its actions and its moves', async () => {
    phone(true)
    await draw([
      [2, 'List', { id: 'sprint', label: 'Sprint' }, ['move'], [3]],
      [3, 'ListItem', { id: 'a', title: 'Print the plans', actions }, ['action'], []],
    ])
    const menus = globalThis.document.querySelectorAll('[data-slot="item"] button[aria-haspopup="menu"]')

    expect(menus).toHaveLength(1)
  })

  test('puts several actions into one menu, which sends the chosen one', async () => {
    phone(true)
    const { sent } = await draw([row()])

    expect([button('Move up'), button('Remove')]).toEqual([null, null])
    await press(button('Actions of Print the plans') ?? document.body)
    await click([...document.querySelectorAll('[role="menuitem"]')].find((entry) => entry.textContent === 'Remove'))

    expect(sent).toEqual([['action', 'remove']])
  })

  test('keeps round pictures as large as their size says, and small ones large enough to see', async () => {
    phone(true)
    const face = (name: string, size?: string) => ({ kind: 'avatar', name, ...(size && { size }) })
    await draw([
      [2, 'List', { label: 'Crew' }, [], [3]],
      [3, 'ListItem', { title: 'Watch', leading: [face('Pia Nord'), face('Mira Holt', 'medium')] }, ['press'], []],
    ])
    const sizes = [...document.querySelectorAll<HTMLElement>('[data-lead] [style*="min-width"]')].map((one) => one.style.minWidth)

    expect(sizes).toEqual(['28px', '32px'])
  })

  test('keeps a single action as its button', async () => {
    phone(true)
    await draw([row(actions.slice(0, 1))])

    expect(button('Move up')).not.toBeNull()
  })

  test('shows every action as a button on a wider window', async () => {
    phone(false)
    await draw([row()])

    expect([button('Move up'), button('Remove')].every((each) => each !== null)).toBe(true)
  })
})

describe('the title of a page', () => {
  test('is also the one of the browser tab', async () => {
    await draw([[2, 'Text', {}, [], ['x']]], {}, { title: 'Harbour website' })

    expect(document.querySelector('[data-testid="tab"]')?.textContent).toBe('Harbour website')
  })

  test('can differ in the browser tab from the heading', async () => {
    await draw([[2, 'Text', {}, [], ['x']]], {}, { title: 'Harbour website', tabTitle: 'Backlog of Harbour website' })

    expect(document.querySelector('[data-testid="tab"]')?.textContent).toBe('Backlog of Harbour website')
    expect(document.body.textContent).toContain('Harbour website')
  })
})
