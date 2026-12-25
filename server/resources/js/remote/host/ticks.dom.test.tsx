import { act } from 'react'
import { EditorView } from 'prosemirror-view'
import { afterEach, describe, expect, test, vi } from 'vitest'
import './richtext.tsx'
import { cleanup, draw } from './testing.dom.tsx'

for (const [name, size] of [['offsetWidth', 800], ['offsetHeight', 600], ['clientWidth', 800], ['clientHeight', 600]] as const) Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => size })

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})

const task = (mark: string) => ({ type: 'doc', content: [{ type: 'paragraph', attrs: { list: { numId: null, level: 0, kind: 'bullet', format: 'bullet', text: mark } }, content: [{ type: 'text', text: 'Print arrivals' }] }] })

const shown = (container: HTMLElement) => vi.waitFor(() => act(async () => expect(container.querySelector('.ProseMirror')).not.toBeNull()))

const columns = [{ id: 'todo', title: 'To Do', add: 'Add to To Do' }]

async function tick(container: HTMLElement) {
  vi.spyOn(EditorView.prototype, 'posAtCoords').mockReturnValue({ pos: 1, inside: 0, affinity: 0 })
  await act(async () => {
    container.querySelector('[data-check]')?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))
  })
}

describe('a board of a plugin page', () => {
  test('with a listener for entries a line under the column sends the title', async () => {
    const view = await draw([[2, 'Board', { label: 'Work', columns, cards: [] }, ['add', 'quickadd'], []]])
    const line = view.container.querySelector<HTMLInputElement>('input[aria-label="Add to To Do"]')
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set
    await act(async () => {
      set?.call(line, 'Login')
      line?.dispatchEvent(new Event('input', { bubbles: true }))
    })
    await act(async () => void line?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })))

    expect(view.sent).toEqual([['quickadd', { column: 'todo', title: 'Login' }]])
  })

  test('without it there is the button only', async () => {
    const view = await draw([[2, 'Board', { label: 'Work', columns, cards: [] }, ['add'], []]])

    expect(view.container.querySelector('input')).toBeNull()
    expect(view.container.querySelector('button[aria-label="Add to To Do"]')).not.toBeNull()
  })

  test('a card shows its signal colour', async () => {
    const cards = [{ id: '1', column: 'todo', title: 'Login', signal: 'red' }]
    const view = await draw([[2, 'Board', { label: 'Work', columns, cards }, [], []]])

    await vi.waitFor(() => expect(view.container.querySelector('[data-slot="card-signal"]')).not.toBeNull())
  })
})

describe('a text that is read', () => {
  test('lets the reader tick and hands the new text to the page', async () => {
    const view = await draw([[2, 'RichText', { label: 'Page', value: task('☐'), readOnly: true }, ['check'], []]])
    await shown(view.container)

    await tick(view.container)

    expect(view.sent.map(([name]) => name)).toEqual(['check'])
    expect(JSON.stringify(view.sent[0]?.[1])).toContain('☑')
  })

  test('stays as it is when the page does not listen', async () => {
    const view = await draw([[2, 'RichText', { label: 'Page', value: task('☐'), readOnly: true }, [], []]])
    await shown(view.container)

    await tick(view.container)

    expect(view.sent).toEqual([])
    expect(view.container.querySelector('[data-check="done"]')).toBeNull()
  })

  test('takes the keyboard when the page asks for it', async () => {
    const view = await draw([[2, 'RichText', { label: 'Page', value: null, autoFocus: true }, ['save'], []]])

    await vi.waitFor(() => act(async () => expect(document.activeElement).toBe(view.container.querySelector('[role="textbox"]'))))
  })
})
