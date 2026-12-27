import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeAll, describe, expect, test, vi } from 'vitest'
import { applyCommit, emptyTree } from '@a-cloud/ui/check'
import type { WireNode } from '@a-cloud/ui/protocol'
import { useAppBar } from '@/ui/appBar'
import type { MenuEntry } from '@/ui/Menu'
import { NAV_SLOT, slotTarget } from '@/ui/slot'
import { RemoteNode } from './RemoteNode.tsx'
import { prepareLateParts } from './lateParts.ts'
import { createSession, type Session } from './session.ts'

vi.mock('@inertiajs/react', async (importOriginal) => ({ ...(await importOriginal<object>()), Head: () => null }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' }

let cleanup = () => {}

afterEach(() => cleanup())

async function draw(wires: WireNode[], emit?: Session['emit']): Promise<HTMLElement> {
  await prepareLateParts()
  const paged = wires[0]?.[1] === 'Page' ? { nodes: wires, roots: [2] } : { nodes: [[1, 'Page', { title: 'x' }, [], [2]], ...wires] satisfies WireNode[], roots: [1] }
  const tree = applyCommit(emptyTree, paged, () => true)
  const session: Session = { ...createSession(plugin), node: (id) => tree.nodes.get(id), link: (path) => `/apps/notes${path}`, ...(emit ? { emit } : {}) }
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

  test('Avatar keeps its frame beside text that wants the whole row', async () => {
    const drawn = await draw([one('Avatar', { name: 'Pia Nord', size: 'large' })])
    const frame = drawn.querySelector('[data-slot="avatar"]')?.parentElement
    expect(frame?.style.minWidth).toBe('64px')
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

  test('AppHeader takes the square of its thing and says whose page it is', async () => {
    const drawn = await draw([one('AppHeader', { title: 'Harbour app', colour: '#4f5bd5' })])

    expect(drawn.querySelector('[data-slot="page-head"] h1')?.textContent).toBe('Harbour app')
    expect(drawn.querySelector<HTMLElement>('[data-slot="page-head"] [data-slot="avatar"]')?.dataset.initials).toBe('H')
    expect(drawn.textContent).toContain('From Notes')
  })

  test('Tabs with addresses are links', async () => {
    const drawn = await draw([one('Stack', {}, [3]), [3, 'Tabs', { label: 'Views', active: 'a', items: [{ id: 'a', label: 'Board', to: '/board' }] }, [], []]])

    expect(drawn.querySelector('nav[aria-label="Views"] a[aria-current="page"]')?.getAttribute('href')).toBe('/apps/notes/board')
  })

  test('NavSection and NavItem go into the side bar', async () => {
    const side = document.createElement('div')
    document.body.append(side)
    act(() => slotTarget(NAV_SLOT)(side))

    await draw([one('NavSection', { title: 'Projects' }, [3]), [3, 'NavItem', { label: 'Harbour app', to: '/har', colour: '#4f5bd5' }, [], []]])

    expect(side.querySelector('h2')?.textContent).toBe('Projects')
    expect(side.querySelector('a')?.getAttribute('href')).toBe('/apps/notes/har')
    act(() => slotTarget(NAV_SLOT)(null))
    side.remove()
  })

  test('NavAction is the main action of the app', async () => {
    let primary = ''
    function Bar() {
      primary = useAppBar().primary?.label ?? ''
      return null
    }
    const probe = createRoot(document.createElement('div'))
    act(() => probe.render(<Bar />))

    await draw([[2, 'NavAction', { label: 'Create issue' }, ['press'], []]])

    expect(primary).toBe('Create issue')
    act(() => probe.unmount())
  })

  test('NavAction offers its kinds and tells which one was chosen', async () => {
    let entries: readonly MenuEntry[] = []
    function Bar() {
      entries = useAppBar().primary?.entries ?? []
      return null
    }
    const probe = createRoot(document.createElement('div'))
    act(() => probe.render(<Bar />))

    const emit = vi.fn<Session['emit']>()
    await draw([[2, 'NavAction', { label: 'New', items: [{ id: 'document', label: 'Document' }, { id: 'sheet', label: 'Spreadsheet' }] }, ['choose'], []]], emit)
    const sheet = entries.find((entry) => entry.id === 'sheet')
    if (sheet && 'onSelect' in sheet) sheet.onSelect?.()

    expect(entries.map(({ id }) => id)).toEqual(['document', 'sheet'])
    expect(emit.mock.calls).toEqual([[2, 'choose', 'sheet']])
    act(() => probe.unmount())
  })

  test('SidePanel is a labelled panel that can be closed', async () => {
    const drawn = await draw([[2, 'SidePanel', { label: 'HAR-4' }, ['close'], []]])

    expect(drawn.querySelector('aside[aria-label="HAR-4"]')).not.toBeNull()
    expect(drawn.querySelector('button[aria-label="Close"]')).not.toBeNull()
    expect(drawn.querySelector('h2')?.textContent).toBe('HAR-4')
    expect(drawn.textContent).toContain('From Notes')
  })

  test('IconButton says whether it is pressed', async () => {
    const drawn = await draw([[2, 'IconButton', { icon: 'star', label: 'Star', pressed: true }, ['press'], []]])

    expect(drawn.querySelector('button[aria-label="Star"]')?.getAttribute('aria-pressed')).toBe('true')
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

describe('a board is drawn from its data', () => {
  const columns = [
    { id: 'todo', title: 'To Do', add: 'Add to To Do' },
    { id: 'doing', title: 'In Progress', limit: 0 },
  ]
  const cards = [{ id: 'HAR-4', column: 'doing', lane: 'pia', title: 'Print the list', leading: [{ kind: 'text', text: 'HAR-4' }], marks: [{ kind: 'tag', label: 'ports', to: '/tags' }] }]

  beforeAll(() => {
    for (const [name, size] of [['offsetWidth', 256], ['offsetHeight', 600], ['clientWidth', 256], ['clientHeight', 600]] as const) {
      Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => size })
    }
  })

  test('with column counts, limits, lanes and card marks', async () => {
    const drawn = await draw([[2, 'Board', { label: 'Sprint', columns, cards, lanes: [{ id: 'pia', title: 'Pia Nord', marks: [{ kind: 'avatar', name: 'Pia Nord' }] }], selected: 'HAR-4' }, ['add', 'open'], []]])

    expect([...drawn.querySelectorAll('[data-slot="board-head"] h2')].map((head) => head.textContent)).toEqual(['To Do', 'In Progress'])
    expect(drawn.querySelectorAll('[data-slot="board-head"]')[1]?.textContent).toContain('1/0')
    expect(drawn.querySelector('[data-slot="board-lane"] h3')?.textContent).toBe('Pia Nord')
    expect(drawn.querySelector('button[aria-current="true"]')?.textContent).toContain('ports')
    expect(drawn.querySelector('button[aria-label="Add to To Do"]')).not.toBeNull()
    expect(drawn.querySelector('button a')).toBeNull()
  })
})

describe('the buttons of a form', () => {
  test('stand together at the right, after the fields', async () => {
    const container = await draw([
      [2, 'Form', { label: 'Request' }, ['submit'], [3, 4, 5]],
      [3, 'TextField', { label: 'Boat', value: '' }, ['change'], []],
      [4, 'Button', { variant: 'text' }, ['press'], ['Cancel']],
      [5, 'Button', { type: 'submit', variant: 'filled' }, [], ['Send']],
    ])
    const actions = container.querySelector('[data-slot="dialog-actions"]')

    expect([actions?.textContent, actions?.className.includes('justify-end')]).toEqual(['CancelSend', true])
  })
})

describe('a side panel on a phone', () => {
  test('that is there when the page is opened is closed unless the address asked for it', async () => {
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: true, media: query, addEventListener: () => undefined, removeEventListener: () => undefined }))
    const sent: string[] = []
    const emit: Session['emit'] = (_, name) => sent.push(name)
    const panel = (linked: boolean): WireNode[] => [
      [2, 'Page', { title: 'x' }, [], [3]],
      [3, 'SidePanel', { label: 'Issue', linked }, ['close'], []],
    ]

    for (const linked of [false, true]) await draw(panel(linked), emit)

    expect([sent, document.querySelector('[role="dialog"]')?.textContent?.includes('Issue')]).toEqual([['close'], true])
    vi.unstubAllGlobals()
  })
})
