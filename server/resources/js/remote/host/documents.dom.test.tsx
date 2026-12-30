import { act } from 'react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

afterEach(() => {
  cleanup()
  localStorage.clear()
})

const one = (type: string, props: object, events: string[] = [], children: (number | string)[] = []): WireNode => [2, type, { ...props }, events, children]
const item = (name: string) => document.querySelector(`[role="treeitem"][aria-label="${name}"]`)
const key = (target: Element | null | undefined, name: string, shiftKey = false) => act(async () => void target?.dispatchEvent(new KeyboardEvent('keydown', { key: name, shiftKey, bubbles: true })))

const pages = [
  { key: 'home', title: 'Home', mark: '🏠', children: true },
  { key: 'plan', parent: 'home', title: 'Plan', icon: 'note' },
  { key: 'notes', title: 'Notes' },
]
const tree = (events: string[] = []) => one('Tree', { label: 'Pages', nodes: pages, current: 'notes' }, events)

describe('the title of a document', () => {
  test('is typed in large letters without a box and saved on leaving', async () => {
    const { container, sent } = await draw([one('TitleField', { label: 'Page title', value: 'Roadmap' }, ['commit'])])
    const field = container.querySelector('textarea')

    expect([field?.getAttribute('aria-label'), field?.value, field?.className.includes('text-2xl')]).toEqual(['Page title', 'Roadmap', true])
    await act(async () => {
      field?.focus()
      Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(field, 'Plans')
      field?.dispatchEvent(new Event('input', { bubbles: true }))
    })
    await act(async () => field?.blur())

    expect(sent).toEqual([['commit', 'Plans']])
  })

  test('Enter goes on to the text', async () => {
    const { container } = await draw([one('Stack', {}, [], [3, 4]), [3, 'TitleField', { label: 'Page title', value: 'Roadmap' }, ['commit'], []], [4, 'TextField', { label: 'Text', value: '' }, ['change'], []]])

    await key(container.querySelector('textarea'), 'Enter')

    expect(document.activeElement).toBe(container.querySelector('input'))
  })

  test('mod+enter saves it and is left to the page', async () => {
    const { container, sent } = await draw([one('TitleField', { label: 'Page title', value: 'Roadmap' }, ['commit'])])
    const field = container.querySelector('textarea')
    const reached = vi.fn((event: KeyboardEvent) => event.defaultPrevented)
    document.addEventListener('keydown', reached)
    await act(async () => {
      field?.focus()
      Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(field, 'Plans')
      field?.dispatchEvent(new Event('input', { bubbles: true }))
    })

    await act(async () => void field?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', metaKey: true, bubbles: true })))
    document.removeEventListener('keydown', reached)

    expect([sent, reached.mock.results.map((result) => result.value)]).toEqual([[['commit', 'Plans']], [false]])
  })

  test('is read in the same letters', async () => {
    const { container } = await draw([one('TitleField', { label: 'Page title', value: 'Roadmap', readOnly: true })])
    const title = container.querySelector('h2')

    expect([title?.textContent, title?.className.includes('text-2xl')]).toEqual(['Roadmap', true])
  })
})

describe('a form', () => {
  const form: WireNode[] = [
    [2, 'Form', { label: 'Request' }, ['submit'], [3]],
    [3, 'TextField', { label: 'Notes', value: '', multiline: true }, ['change'], []],
  ]

  test('is sent with mod+enter from a text of several lines, and plain enter stays a new line', async () => {
    const { container, sent } = await draw(form)
    const field = container.querySelector('textarea')

    await key(field, 'Enter')
    expect(sent).toEqual([])
    await act(async () => void field?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true, bubbles: true, cancelable: true })))

    expect(sent.at(-1)?.[0]).toBe('submit')
  })
})

describe('a tree of pages', () => {
  test('shows one mark per entry and opens branches, which it keeps', async () => {
    await draw([tree()])
    expect([item('Home')?.textContent, item('Plan')]).toEqual(['🏠Home', null])

    await click(item('Home')?.querySelector('button[aria-label="Expand"]'))
    expect(item('Plan')?.querySelector('svg')).not.toBeNull()
    cleanup()
    await draw([tree()])

    expect(item('Plan')).not.toBeNull()
  })

  test('opens and moves entries from the keyboard', async () => {
    const { sent } = await draw([tree(['open', 'move'])])

    await key(item('Notes'), 'Enter')
    await key(item('Notes'), 'ArrowUp', true)

    expect(sent).toEqual([
      ['open', 'notes'],
      ['move', { key: 'notes', parent: null, before: 'home' }],
    ])
  })
})

describe('the page that is open', () => {
  const at = (current: string): WireNode => [2, 'Tree', { label: 'Pages', nodes: [...pages, { key: 'log', parent: 'home', title: 'Log' }], current }, [], []]

  test('its way opens every time the current page changes, also after it was closed', async () => {
    const { update } = await draw([at('plan')])
    await click(item('Home')?.querySelector('button[aria-label="Collapse"]'))
    expect(item('Log')).toBeNull()

    await update(at('log'))

    expect(item('Log')?.getAttribute('aria-current')).toBe('page')
  })

  test('comes into view in the side column, and leaves a page where it is', async () => {
    const seen = vi.spyOn(Element.prototype, 'scrollIntoView')
    const column = document.createElement('aside')
    document.body.append(column)
    const { container, update } = await draw([at('notes')])
    expect(seen).not.toHaveBeenCalled()
    column.append(container)

    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 5000, 100, 29))
    await update(at('plan'))

    expect(seen.mock.contexts).toEqual([item('Plan')])
    vi.restoreAllMocks()
    column.remove()
  })
})

describe('the width of a page', () => {
  const page = (width?: string): WireNode[] => [
    [2, 'Stack', {}, [], [3]],
    [3, 'Text', {}, [], [width ?? 'full']],
  ]

  test('a readable page holds a column in the middle', async () => {
    const { container } = await draw(page(), {}, { width: 'readable' })

    expect(container.querySelector('[data-slot="page-body"]')?.parentElement?.className).toContain('max-w-3xl')
  })

  test('the title, its lead and a header share the edge of a readable page', async () => {
    const plain = await draw(page(), {}, { width: 'readable', lead: 'All of them' })
    const headed = await draw([[2, 'AppHeader', { title: 'Pages' }, [], [3]], [3, 'Text', {}, [], ['Open harbour']]], {}, { width: 'readable' })

    const column = plain.container.querySelector('[data-slot="page-width"]')
    expect(column?.querySelector('h1')).not.toBeNull()
    expect(column?.textContent).toContain('All of them')
    expect(headed.container.querySelector('[data-slot="page-width"] [data-slot="page-head"]')?.textContent).toContain('Open harbour')
  })

  test('a page is wide unless it says otherwise', async () => {
    const { container } = await draw(page(), {}, {})

    expect(container.querySelector('[data-slot="page-width"]')).toBeNull()
  })
})

describe('the menu of an entry in a tree', () => {
  const entry = { key: 'notes', title: 'Notes', actions: [{ id: 'remove', icon: 'trash', label: 'Remove', danger: true }] }

  test('sends what was chosen for which entry', async () => {
    const { container, sent } = await draw([one('Tree', { label: 'Pages', nodes: [entry] }, ['action'])])
    const trigger = container.querySelector('button[aria-label="More for Notes"]')

    await act(async () => void trigger?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))
    await click(document.querySelector('[role="menuitem"]'))

    expect(sent).toEqual([['action', { key: 'notes', action: 'remove' }]])
  })

  test('is not there when nothing listens', async () => {
    const { container } = await draw([one('Tree', { label: 'Pages', nodes: [entry] }, [])])

    expect(container.querySelector('button[aria-label="More for Notes"]')).toBeNull()
  })
})
