import { act } from 'react'
import { afterEach, beforeAll, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), usePage: () => ({ props: { me: { isAdmin: true } } }) }))

class Upload {
  static held: Upload[] = []
  status = 0
  statusText = ''
  responseText = ''
  upload: { onprogress: ((event: unknown) => void) | null } = { onprogress: null }
  onload: (() => void) | null = null
  onerror: (() => void) | null = null
  open() {}
  setRequestHeader() {}
  send() {
    Upload.held.push(this)
  }
  answer(status: number, body: object) {
    this.status = status
    this.responseText = JSON.stringify(body)
    this.onload?.()
  }
}

let narrow = false

beforeAll(() => {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: narrow, media: query, addEventListener: () => undefined, removeEventListener: () => undefined }))
  for (const [name, size] of [['offsetWidth', 800], ['offsetHeight', 600], ['clientWidth', 800], ['clientHeight', 600]] as const) Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => size })
})

afterEach(() => {
  cleanup()
  narrow = false
  Upload.held = []
  vi.unstubAllGlobals()
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: narrow, media: query, addEventListener: () => undefined, removeEventListener: () => undefined }))
})

const columns = [
  { key: 'summary', title: 'Summary', grow: true },
  { key: 'assignee', title: 'Assignee' },
  { key: 'updated', title: 'Updated', hideOnNarrow: true },
]
const table: WireNode = [2, 'Table', { label: 'Issues', columns, rows: [{ id: '1', cells: ['Fix it', 'Ada', 'today'] }] }, [], []]
const headings = () => [...document.querySelectorAll('th')].map((heading) => heading.textContent)
const button = (text: string) => [...document.querySelectorAll('button')].find((each) => each.textContent === text)

describe('a table on a narrow screen', () => {
  test('keeps room for its wide column and the first one in view', async () => {
    const { container } = await draw([table])

    expect(Number.parseInt(container.querySelector('table')?.style.minWidth ?? '0', 10)).toBeGreaterThanOrEqual(256 + 2 * 144)
    expect(container.querySelector('tbody td')?.className).toContain('sticky')
  })

  test('leaves out the columns that may be left out', async () => {
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(private told: (entries: { contentRect: { width: number; height: number } }[]) => void) {}
        observe = () => this.told([{ contentRect: { width: 420, height: 600 } }])
        unobserve = () => undefined
        disconnect = () => undefined
      },
    )

    await draw([table])

    expect(headings()).toEqual(['Summary', 'Assignee'])
  })
})

const form: WireNode[] = [
  [2, 'Form', {}, ['submit'], [3, 4, 5]],
  [3, 'FileField', { label: 'File' }, ['change'], []],
  [4, 'Button', { type: 'submit', variant: 'filled' }, [], ['Add']],
  [5, 'Button', { variant: 'text' }, ['press'], ['Cancel']],
]

async function choose() {
  vi.stubGlobal('XMLHttpRequest', Upload)
  const drawn = await draw(form)
  const input = drawn.container.querySelector('input[type="file"]')
  if (!(input instanceof HTMLInputElement)) throw new Error('no file input')
  Object.defineProperty(input, 'files', { configurable: true, value: [new File(['x'], 'plan.txt')] })
  await act(async () => void input.dispatchEvent(new Event('change', { bubbles: true })))
  return drawn
}

const submit = (container: HTMLElement) => act(async () => void container.querySelector('form')?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })))

describe('a form that is uploading', () => {
  test('is not sent until the file has arrived', async () => {
    const { container, sent } = await choose()

    expect(button('Add')?.disabled).toBe(true)
    expect(button('Cancel')?.disabled).toBe(false)
    await submit(container)
    expect(sent).toEqual([])

    await act(async () => Upload.held[0]?.answer(200, { id: 'u1' }))
    expect(button('Add')?.disabled).toBe(false)
    await submit(container)

    expect(sent.map(([name]) => name)).toEqual(['change', 'submit'])
  })

  test('says when the file did not arrive and lets the form go', async () => {
    const { container } = await choose()

    await act(async () => Upload.held[0]?.answer(500, {}))

    expect(container.querySelector('[role="alert"]')).not.toBeNull()
    expect(button('Add')?.disabled).toBe(false)
  })
})

describe('what a page may hold', () => {
  test('words in a callout and in a stack are drawn', async () => {
    const { container } = await draw([[2, 'Callout', {}, [], ['Two issues are open']]])

    expect(container.textContent).toContain('Two issues are open')
  })

  test('something else than a row in a list is drawn as one', async () => {
    const { container } = await draw([
      [2, 'List', {}, [], [3]],
      [3, 'Text', {}, [], ['Nothing yet']],
    ])

    expect(container.querySelector('ul > li')?.textContent).toBe('Nothing yet')
  })

  test('a button is as wide as its words unless it is to stretch', async () => {
    const { container } = await draw([
      [2, 'Stack', {}, [], [3, 4]],
      [3, 'Button', {}, [], ['Short']],
      [4, 'Button', { stretch: true }, [], ['Long']],
    ])

    expect([...container.querySelectorAll('button')].map((each) => each.className.split(' ').filter((name) => name === 'w-fit' || name === 'w-full'))).toEqual([['w-fit'], ['w-full']])
  })
})

describe('a name typed in place', () => {
  const named = (props: object): WireNode => [2, 'NameField', { label: 'Name', initial: 'Home', ...props }, ['save'], []]

  test('waits while the plugin is asking the server', async () => {
    const { container, session, sent } = await draw([named({})])
    const input = container.querySelector('input')

    await act(async () => session.setVisiting(true))
    await act(async () => void input?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })))

    expect(container.querySelector('button[aria-label="Save"]')?.hasAttribute('disabled')).toBe(true)
    expect(sent).toEqual([])
  })

  test('shows why it was turned down', async () => {
    const { container } = await draw([named({ problem: 'That name is taken' })])

    expect(container.querySelector('[role="alert"]')?.textContent).toBe('That name is taken')
  })
})

describe('the icons of files', () => {
  test('a row carries a file icon', async () => {
    const { container } = await draw([
      [2, 'List', {}, [], [3]],
      [3, 'ListItem', { title: 'plan.txt', leading: [{ kind: 'icon', icon: 'file', label: 'File' }] }, [], []],
    ])

    await click(container.querySelector('li'))
    expect(container.querySelector('svg')).not.toBeNull()
  })
})

describe('what a page sets on a control is drawn', () => {
  test('a text field that reports each letter shows its placeholder', async () => {
    const { container } = await draw([[2, 'TextField', { label: 'Search', value: '', placeholder: 'Key or words' }, ['change'], []]])

    expect(container.querySelector('input')?.getAttribute('placeholder')).toBe('Key or words')
  })

  test('a compact choice keeps its signal colour when closed', async () => {
    const options = [{ value: 'p', label: 'In progress', signal: 'blue' }]
    const { container } = await draw([[2, 'Select', { label: 'Status', value: 'p', options, compact: true }, ['change'], []]])

    expect(container.querySelector('[data-slot="select"] span[aria-hidden="true"]')).not.toBeNull()
  })

  test('tabs that do not fit fade at the end', async () => {
    vi.stubGlobal('requestAnimationFrame', (run: () => void) => (run(), 1))
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(private read: () => void) {}
        observe() {
          this.read()
        }
        disconnect() {}
      },
    )
    Object.defineProperty(HTMLElement.prototype, 'scrollWidth', { configurable: true, get: () => 2000 })

    const { container } = await draw([[2, 'Tabs', { label: 'Views', active: 'a', items: [{ id: 'a', label: 'Summary' }] }, ['change'], []]])

    expect(container.querySelector('[role="tablist"]')?.className).toContain('mask-r-from')
    Reflect.deleteProperty(HTMLElement.prototype, 'scrollWidth')
  })
})
