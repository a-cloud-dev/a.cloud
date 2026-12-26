import { act, useReducer } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { entryOf } from '@/test-utils'
import { BrowserSurface } from './BrowserSurface'
import { reduceSelection, selectOnly } from './selection'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), usePage: () => ({ props: { me: { id: 1 } } }) }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const entries = [entryOf({ id: 1 }), entryOf({ id: 2 })]
const scrolled = vi.spyOn(HTMLElement.prototype, 'scrollTo').mockImplementation(() => undefined)
const nothing = () => undefined
const host = document.body.appendChild(document.createElement('div'))
let root: Root

beforeEach(() => {
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(40)
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(300)
  root = createRoot(host)
})

afterEach(() => act(() => root.unmount()))

function Files({ layout, total }: { layout: 'list' | 'grid'; total: number }) {
  const [selection, move] = useReducer(reduceSelection, selectOnly(1))
  return (
    <BrowserSurface
      entries={entries}
      total={total}
      layout={layout}
      paged={false}
      canOpen
      sorting={{ key: 'name', dir: 'asc' }}
      selection={selection}
      canDropFiles={false}
      editing={null}
      canDropEntries={false}
      label="My files"
      empty={null}
      menu={[]}
      onSort={nothing}
      onSelection={move}
      onOpen={nothing}
      onShortcut={nothing}
      onFilesDropped={nothing}
      onEntriesDropped={nothing}
      entryMenu={() => []}
      editorFor={() => null}
    />
  )
}

const show = (layout: 'list' | 'grid', total = entries.length) => act(async () => root.render(<Files layout={layout} total={total} />))

test('a switch to the grid leaves the page where it is', async () => {
  await show('list')
  const page = host.querySelector('[scroll-region]')
  if (page) page.scrollTop = 30
  scrolled.mockClear()
  await show('grid')

  expect(document.getElementById('entry-1')?.getAttribute('role')).toBe('gridcell')
  expect(scrolled.mock.calls.flat()).not.toContainEqual(expect.not.objectContaining({ top: 30 }))
})

test('an arrow key brings the next tile into view', async () => {
  await show('grid')
  scrolled.mockClear()
  await act(async () => void host.querySelector('[role="grid"]')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true })))

  expect(document.getElementById('entry-2')).not.toBeNull()
  expect(scrolled.mock.contexts).toContain(host.querySelector('[scroll-region]'))
})

test('the list says how long it is although it holds only its first page', async () => {
  const said = () => host.querySelector('[role="grid"]')?.getAttribute('aria-rowcount')
  await show('list', 1200)
  expect(said()).toBe('1201')
  await show('grid', 1200)
  expect(said()).toBe('-1')
})
