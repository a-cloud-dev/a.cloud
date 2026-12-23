import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test } from 'vitest'
import { TreeItem } from './TreeItem'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const labels = { tree: 'Pages', expand: 'Open', collapse: 'Close', untitled: 'Untitled', addChild: 'Add', moveKeys: '' }
const row = { node: { key: 'a', parentKey: null, title: 'Release checklist', hasChildren: false }, depth: 0, open: false, isWaiting: false, position: 1, count: 1 }

test('a name uses the whole row, the buttons take room only when the row is used, and a cut name is told in full', async () => {
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  const nothing = () => undefined
  await act(async () =>
    root.render(
      <TreeItem row={row} labels={labels} isCurrent={false} isReachable sortable={false} over={null} register={nothing} onFocus={nothing} onKeyDown={nothing} onOpen={nothing} onToggle={nothing} onAdd={nothing} onDragStart={nothing} onDragOver={nothing} onDragLeave={nothing} onDrop={nothing} />,
    ),
  )
  const name = host.querySelector('[data-slot="tree-name"]')
  if (name) Object.defineProperty(name, 'scrollWidth', { value: 200 })
  await act(async () => void name?.dispatchEvent(new MouseEvent('mouseover', { bubbles: true })))

  expect([name?.getAttribute('title'), host.querySelector('button')?.parentElement?.className]).toEqual(['Release checklist', expect.stringContaining('can-hover:w-0')])
  await act(async () => root.unmount())
  host.remove()
})
