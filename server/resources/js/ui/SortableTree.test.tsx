import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test } from 'vitest'
import { SortableTree, type SortableTreeProps } from './SortableTree'

const nothing = () => undefined
const props: SortableTreeProps = {
  nodes: [
    { key: 'home', parentKey: null, title: 'Home', hasChildren: true, emoji: '🏠', href: '/pages/home' },
    { key: 'draft', parentKey: 'home', title: '', hasChildren: false, muted: true },
    { key: 'team', parentKey: null, title: 'Team', hasChildren: true },
  ],
  openKeys: ['home'],
  currentKey: 'draft',
  labels: { tree: 'Pages', expand: 'Expand', collapse: 'Collapse', untitled: 'Untitled', addChild: 'Add child page', moveKeys: 'Shift and arrow keys move a page' },
  onOpen: nothing,
  onToggle: nothing,
}

const items = (html: string) => html.match(/<div role="treeitem"[^>]*>/g) ?? []

test('says level, place and state of every row and lets the tab key reach only the current one', () => {
  const rows = items(renderToStaticMarkup(<SortableTree {...props} />))
  expect(rows).toHaveLength(3)
  expect(rows[0]).toMatch(/aria-label="Home" aria-level="1" aria-posinset="1" aria-setsize="2" aria-expanded="true".*tabindex="-1"/i)
  expect(rows[1]).toMatch(/aria-label="Untitled" aria-level="2".*aria-current="page".*tabindex="0"/i)
  expect(rows[1]).not.toContain('aria-expanded')
  expect(rows[2]).toContain('aria-expanded="false"')
})

test('offers moving and adding only when somebody listens', () => {
  const still = renderToStaticMarkup(<SortableTree {...props} />)
  expect(still).not.toMatch(/draggable="true"|Add child page|aria-description/)
  const live = renderToStaticMarkup(<SortableTree {...props} onMove={nothing} onAdd={nothing} />)
  expect(items(live).every((row) => row.includes('draggable="true"'))).toBe(true)
  expect(live).toContain('Shift and arrow keys move a page')
  expect(live).toContain('aria-label="Add child page"')
})

test('a node with an address is a link, so that it opens in a new tab as well', () => {
  expect(renderToStaticMarkup(<SortableTree {...props} />)).toContain('<a href="/pages/home"')
})
