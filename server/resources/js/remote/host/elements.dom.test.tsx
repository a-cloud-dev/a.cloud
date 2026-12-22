import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test } from 'vitest'
import { applyCommit, emptyTree } from '@a-cloud/ui/check'
import type { WireNode } from '@a-cloud/ui/protocol'
import { RemoteNode } from './RemoteNode.tsx'
import { createSession, type Session } from './session.ts'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' }

let cleanup = () => {}

afterEach(() => cleanup())

async function draw(wires: WireNode[]): Promise<HTMLElement> {
  const tree = applyCommit(emptyTree, { nodes: [[1, 'Page', { title: 'x' }, [], [2]], ...wires], roots: [1] }, () => true)
  const session: Session = { ...createSession(plugin), node: (id) => tree.nodes.get(id), link: (path) => `/apps/notes${path}` }
  const container = document.createElement('div')
  document.body.append(container)
  const root = createRoot(container)
  await act(async () => root.render(<RemoteNode session={session} id={2} />))
  cleanup = () => {
    act(() => root.unmount())
    container.remove()
  }
  return container
}

const one = (type: string, props: object, children: (number | string)[] = []): WireNode => [2, type, { ...props }, [], children]
const text = (id: number, content: string): WireNode => [id, 'Text', {}, [], [content]]
const slot = (container: HTMLElement, name: string) => container.querySelector(`[data-slot="${name}"]`)

describe('each element is drawn with the components of the app', () => {
  test('Stack puts its last child aside', async () => {
    const drawn = await draw([one('Stack', { aside: true }, [3, 4]), text(3, 'main'), text(4, 'fields')])

    expect(drawn.querySelector('aside')?.textContent).toBe('fields')
  })

  test('Row holds children beside each other', async () => {
    const drawn = await draw([one('Row', { align: 'end' }, [3]), text(3, 'right')])

    expect(slot(drawn, 'row')?.className).toContain('justify-end')
  })

  test('Text takes a tone and can be struck', async () => {
    const drawn = await draw([one('Text', { tone: 'danger', struck: true }, ['late'])])

    expect(slot(drawn, 'text')?.className).toContain('line-through')
  })

  test('Icon has its label as its name', async () => {
    const drawn = await draw([one('Icon', { icon: 'bug', label: 'Bug', signal: 'red' })])

    expect(drawn.querySelector('[role="img"]')?.getAttribute('aria-label')).toBe('Bug')
  })

  test('Avatar of a thing takes its colour and picks readable text', async () => {
    const drawn = await draw([one('Avatar', { name: 'Harbour app', square: true, colour: '#f9e000' })])
    const avatar = drawn.querySelector<HTMLElement>('[data-slot="avatar"]')

    expect(avatar?.dataset.initials).toBe('H')
    expect(avatar?.style.color).toBe('#000000')
  })

  test('Avatar without a name is a named placeholder', async () => {
    const drawn = await draw([one('Avatar', { label: 'Unassigned' })])

    expect(drawn.querySelector('[role="img"]')?.getAttribute('aria-label')).toBe('Unassigned')
  })

  test('StatusChip links inside the plugin', async () => {
    const drawn = await draw([one('StatusChip', { label: 'To Do', signal: 'gray', to: '/todo' })])

    expect(drawn.querySelector('a')?.getAttribute('href')).toBe('/apps/notes/todo')
    expect(slot(drawn, 'status-chip')?.textContent).toBe('To Do')
  })

  test('Tag shows its label', async () => {
    const drawn = await draw([one('Tag', { label: 'ports', signal: 'blue' })])

    expect(slot(drawn, 'tag')?.textContent).toBe('ports')
  })

  test('ProgressBar says how far it is', async () => {
    const drawn = await draw([one('ProgressBar', { value: 0.4, label: '2 of 5 done' })])

    expect(drawn.querySelector('[role="progressbar"]')?.getAttribute('aria-valuenow')).toBe('40')
  })

  test('ListItem draws marks before and after its title', async () => {
    const drawn = await draw([
      one('List', {}, [3]),
      [3, 'ListItem', { title: 'Print', to: '/1', leading: [{ kind: 'text', text: 'HAR-4', to: '/no' }], trailing: [{ kind: 'tag', label: 'ports', to: '/tags' }] }, [], []],
    ])

    expect([...drawn.querySelectorAll('a')].map((link) => link.getAttribute('href'))).toEqual(['/apps/notes/1', '/apps/notes/tags'])
    expect(drawn.textContent).toContain('HAR-4')
  })
})
