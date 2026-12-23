import { act } from 'react'
import { afterEach, beforeAll, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

beforeAll(async () => {
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(private seen: (entries: { contentRect: { width: number; height: number } }[]) => void) {}
      observe() {
        this.seen([{ contentRect: { width: 1000, height: 600 } }])
      }
      disconnect() {}
      unobserve() {}
    },
  )
  Object.defineProperty(Element.prototype, 'setPointerCapture', { configurable: true, value: () => {} })
  await import('./graph.tsx')
})

afterEach(() => cleanup())

const nodes = [
  { id: 'todo', label: 'To do', signal: 'gray', x: 0, y: 0 },
  { id: 'doing', label: 'In progress', signal: 'blue', x: 248, y: 0 },
]
const edges = [{ source: 'todo', target: 'doing', label: 'Start' }]
const ALL = ['move', 'connect', 'disconnect', 'open', 'add']
const LEFT = 292
const TOP = 278

const graph = async (events = ALL, extra: object = {}) => {
  const wire: WireNode = [2, 'Graph', { label: 'Workflow', nodes, edges, ...extra }, events, []]
  const drawn = await draw([wire])
  await act(() => new Promise((resolve) => setTimeout(resolve, 0)))
  return drawn
}

const state = (id: string) => document.querySelector<HTMLElement>(`[data-node="${id}"]`)
const canvas = () => document.querySelector('[data-slot="graph"]')
const button = (name: string) => document.querySelector(`button[aria-label="${name}"]`)
const press = (target: Element | null, key: string, extra: object = {}) => act(async () => void target?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, ...extra })))
const pointer = (target: Element | null, type: string, clientX: number, clientY: number, pointerType = 'mouse') =>
  act(async () => void target?.dispatchEvent(new PointerEvent(type, { bubbles: true, button: 0, buttons: 1, pointerId: 1, clientX, clientY, pointerType })))
const drag = async (target: Element | null, from: [number, number], to: [number, number], pointerType = 'mouse') => {
  await pointer(target, 'pointerdown', ...from, pointerType)
  await pointer(canvas(), 'pointermove', ...to, pointerType)
  await pointer(canvas(), 'pointerup', ...to, pointerType)
}
const inTodo: [number, number] = [LEFT + 20, TOP + 20]

describe('a workflow of a page', () => {
  test('states and transitions are drawn, and listed for screen readers', async () => {
    const { container } = await graph()

    expect(state('todo')?.textContent).toContain('To do')
    expect(container.querySelector('[data-edge="todo>doing"]')?.textContent).toContain('Start')
    expect([...container.querySelectorAll('ul[aria-label="Workflow"] li')].map((li) => li.textContent)).toEqual(['To do: Start to In progress', 'In progress: no transitions'])
  })

  test('states without a place are placed apart', async () => {
    await graph(ALL, { nodes: nodes.map(({ id, label }) => ({ id, label })) })

    expect(state('todo')?.style.left).not.toBe(state('doing')?.style.left)
  })

  test('a state is dragged on a grid, and a press without a drag opens it', async () => {
    const { sent } = await graph()

    await drag(state('todo'), inTodo, [inTodo[0] + 83, inTodo[1] + 30])
    await drag(state('doing'), [LEFT + 260, TOP + 20], [LEFT + 261, TOP + 20])

    expect(sent).toEqual([
      ['move', { id: 'todo', x: 80, y: 32 }],
      ['open', 'doing'],
    ])
    expect(state('todo')?.style.left).toBe('80px')
  })

  test('the keys move a state, Enter keeps the place and Escape takes it back', async () => {
    const { sent } = await graph()

    await press(state('todo'), 'ArrowDown')
    await press(state('todo'), 'Escape')
    await press(state('todo'), 'ArrowRight')
    await press(state('todo'), 'ArrowRight', { shiftKey: true })
    await press(state('todo'), 'Enter')

    expect(sent).toEqual([['move', { id: 'todo', x: 80, y: 0 }]])
  })

  test('a transition is made by dragging from a state and with the keys', async () => {
    const { sent } = await graph()

    await drag(state('doing')?.parentElement?.querySelector('[data-link="doing"]') ?? null, [LEFT + 416, TOP + 22], inTodo)
    await press(state('doing'), 'c')
    await press(state('doing'), 'ArrowRight')
    await press(state('doing'), 'Enter')

    expect(sent).toEqual([
      ['connect', { from: 'doing', to: 'todo' }],
      ['connect', { from: 'doing', to: 'todo' }],
    ])
  })

  test('a transition is removed from its arrow and with the keys', async () => {
    const { sent, container } = await graph()

    await pointer(container.querySelector('[data-edge="todo>doing"] [data-hit]'), 'pointerdown', 0, 0)
    await click(button('Remove: To do to In progress'))
    await press(state('todo'), 'Delete')
    await press(button('Remove: To do to In progress'), 'Delete')

    expect(sent).toEqual([
      ['disconnect', { from: 'todo', to: 'doing' }],
      ['disconnect', { from: 'todo', to: 'doing' }],
    ])
  })

  test('a new state is asked for where it should stand', async () => {
    const { sent } = await graph()

    await act(async () => void canvas()?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, clientX: LEFT + 100, clientY: TOP + 200 })))

    expect(sent).toEqual([['add', { x: 16, y: 176 }]])
    expect(button('Add a status')).not.toBeNull()
  })

  test('a finger moves a state only after it was picked, else it moves the view', async () => {
    const { sent } = await graph()

    await drag(state('todo'), inTodo, [inTodo[0] + 80, inTodo[1]], 'touch')

    expect(sent).toEqual([])
    expect(document.querySelector<HTMLElement>('[data-slot="graph-world"]')?.style.transform).toContain('372px')
  })

  test('zooming changes the scale and fitting brings it back', async () => {
    await graph()
    const world = () => document.querySelector<HTMLElement>('[data-slot="graph-world"]')?.style.transform

    await click(button('Zoom in'))
    expect(world()).toContain('scale(1.25)')
    await click(button('Show all'))
    expect(world()).toContain('scale(1)')
  })

  test('without listening it is only read', async () => {
    const { sent, container } = await graph(['open'])

    await drag(state('todo'), inTodo, [inTodo[0] + 80, inTodo[1]])
    await press(state('todo'), 'ArrowRight')
    await press(state('todo'), 'Delete')
    await press(state('todo'), 'Enter')

    expect(sent).toEqual([['open', 'todo']])
    expect(container.querySelector('[data-link]')).toBeNull()
    expect(button('Add a status')).toBeNull()
  })

  test('says so when there are no states', async () => {
    const { container } = await graph(ALL, { nodes: [], edges: [], empty: 'No statuses yet' })

    expect(container.textContent).toContain('No statuses yet')
  })
})
