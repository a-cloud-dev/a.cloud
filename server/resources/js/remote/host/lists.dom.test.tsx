import { act } from 'react'
import { afterEach, describe, expect, test } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { carry } from '@/test-page'
import { cleanup, click, draw } from './testing.dom.tsx'

const dragged: (string | null | undefined)[] = []

afterEach(() => {
  cleanup()
  dragged.length = 0
})

const list = (id: number, key: string, label: string, rows: number[]): WireNode => [id, 'List', { id: key, group: 'backlog', label, selectable: true }, ['move', 'select', 'add'], rows]
const item = (id: number, key: string): WireNode => [id, 'ListItem', { id: key, title: `Issue ${key}` }, [], []]

const page: WireNode[] = [[2, 'Stack', {}, [], [3, 4]], list(3, 'sprint', 'Sprint', [5, 6]), list(4, 'later', 'Later', []), item(5, 'a'), item(6, 'b')]

const row = (container: HTMLElement, key: string) => container.querySelector<HTMLElement>(`[data-item="${key}"]`)

const drag = (element: Element | null | undefined, type: string) =>
  act(async () => {
    const event = new Event(type, { bubbles: true, cancelable: true })
    Object.assign(event, { dataTransfer: { setData: () => undefined, setDragImage: (ghost: Element) => dragged.push(ghost.querySelector('[data-drag-count]')?.textContent), types: [] }, clientY: 0 })
    element?.dispatchEvent(event)
  })

const checks = (container: HTMLElement) => [...container.querySelectorAll('[role="checkbox"]')]

describe('lists whose rows are moved', () => {
  test('takes a dragged row into an empty list', async () => {
    const { container, sent } = await draw(page)
    const empty = container.querySelector('[data-list="later"]')

    await drag(row(container, 'a'), 'dragstart')
    await drag(empty, 'dragover')
    await drag(empty, 'drop')

    expect(sent).toEqual([['move', { items: ['a'], list: 'later', before: null }]])
  })

  test('takes a row held by a finger into an empty list', async () => {
    const { container, sent } = await draw(page)
    const [held, empty] = [row(container, 'a'), container.querySelector('[data-list="later"]')]
    if (held && empty) await carry(held, empty)

    expect(sent).toEqual([['move', { items: ['a'], list: 'later', before: null }]])
  })

  test('takes every checked row along', async () => {
    const { container, sent } = await draw(page)
    const empty = container.querySelector('[data-list="later"]')
    for (const check of checks(container)) await click(check)

    await drag(row(container, 'b'), 'dragstart')
    await drag(empty, 'dragover')
    await drag(empty, 'drop')

    expect(sent.at(-1)).toEqual(['move', { items: ['a', 'b'], list: 'later', before: null }])
    expect(dragged).toEqual(['2'])
  })

  test('draws its line on the row the pointer has just entered', async () => {
    const { container } = await draw(page)

    await drag(row(container, 'b'), 'dragstart')
    await drag(row(container, 'a'), 'dragenter')

    expect(row(container, 'a')?.className).toContain('shadow-')
  })

  test('lands where it is dropped, not where the pointer was before', async () => {
    const { container, sent } = await draw(page)

    await drag(row(container, 'b'), 'dragstart')
    await drag(container.querySelector('[data-list="later"]'), 'dragover')
    await drag(row(container, 'a'), 'drop')

    expect(sent).toEqual([['move', { items: ['b'], list: 'sprint', before: 'a' }]])
  })

  test('dims what is being dragged until it is let go', async () => {
    const { container } = await draw(page)

    await drag(row(container, 'a'), 'dragstart')
    await act(async () => new Promise((resolve) => setTimeout(resolve, 5)))
    expect(row(container, 'a')?.className).toContain('opacity-40')
    await drag(row(container, 'a'), 'dragend')
    expect(row(container, 'a')?.className).not.toContain('opacity-40')
  })

  test('is moved with shift and the arrows', async () => {
    const { container, sent } = await draw(page)

    await act(async () => void row(container, 'a')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', shiftKey: true, bubbles: true })))

    expect(sent).toEqual([['move', { items: ['a'], list: 'sprint', before: null }]])
  })

  test('offers the other lists in the menu of a row, for a phone', async () => {
    const { container, sent } = await draw(page)
    const trigger = container.querySelector('[data-item-menu="a"]')

    await act(async () => void trigger?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))
    await click([...document.querySelectorAll('[role="menuitem"]')].find((entry) => entry.textContent === 'Move to Later'))

    expect(sent).toEqual([['move', { items: ['a'], list: 'later', before: null }]])
  })

  test('takes a new row on Enter and stays for the next one', async () => {
    const { container, sent } = await draw(page)
    const input = container.querySelector<HTMLInputElement>('[data-list="sprint"] input[aria-label]:not([type="checkbox"])')

    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(input, ' Write the guide ')
      input?.dispatchEvent(new Event('input', { bubbles: true }))
    })
    await act(async () => void input?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })))

    expect(sent).toEqual([['add', 'Write the guide']])
    expect(input?.value).toBe('')
  })
})

test('the actions of the chosen row are marked to stay in sight, a set one stands apart', async () => {
  const actions = [{ id: 'star', icon: 'star' as const, label: 'Star', pressed: true }, { id: 'remove', icon: 'trash' as const, label: 'Remove' }]
  const { container } = await draw([
    [2, 'List', {}, [], [3, 4]],
    [3, 'ListItem', { id: 'a', title: 'Login', actions }, ['action'], []],
    [4, 'ListItem', { id: 'b', title: 'Logout', selected: true, actions }, ['action'], []],
  ])

  const groups = [...container.querySelectorAll('[data-slot="row-actions"]')]

  expect(groups.map((group) => group.hasAttribute('data-current'))).toEqual([false, true])
  expect(groups.map((group) => group.querySelector('[aria-label="Star"]'))).toEqual([null, null])
})
