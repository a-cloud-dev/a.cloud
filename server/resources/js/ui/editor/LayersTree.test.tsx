import { describe, expect, it } from 'vitest'
import { renderToStaticMarkup } from 'react-dom/server'
import { LayersTree, visibleLayerRows } from './LayersTree'

const nodes = [
  { id: 'group', name: 'Group', parentId: null },
  { id: 'shape', name: 'Shape', parentId: 'group' },
  { id: 'asset', name: 'Unparented asset', parentId: 'missing' },
]

describe('shared LayersTree', () => {
  it('keeps visible nested layers in order and leaves orphaned objects selectable', () => {
    expect(visibleLayerRows(nodes, new Set()).map((row) => [row.item.id, row.level])).toEqual([['group', 1], ['shape', 2], ['asset', 1]])
    expect(visibleLayerRows(nodes, new Set(['group'])).map((row) => row.item.id)).toEqual(['group', 'asset'])
  })

  it('renders reusable tree roles, expansion and selected state', () => {
    const html = renderToStaticMarkup(<LayersTree label="Drawing layers" items={nodes} selected="shape" expandLabel={(name) => `Expand ${name}`} collapseLabel={(name) => `Collapse ${name}`} onSelect={() => undefined} />)
    expect(html).toContain('role="tree" aria-label="Drawing layers"')
    expect(html).toContain('aria-expanded="true"')
    expect(html).toContain('role="treeitem" aria-level="2" aria-selected="true"')
    expect(html.match(/tabindex="0"/g)).toHaveLength(1)
  })
})
