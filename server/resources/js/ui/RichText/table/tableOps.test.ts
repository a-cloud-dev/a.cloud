import { EditorState, TextSelection, type Transaction } from 'prosemirror-state'
import { CellSelection, mergeCells } from 'prosemirror-tables'
import { describe, expect, test } from 'vitest'
import { loadDocument } from '../model/load'
import type { DocumentModel } from '../model/wire'
import { insertColumnAt, insertRowAt, moveColumn, moveRow, selectColumn, selectRow, selectedCells, setCells, setRowHeight, setWidths, tableAt, toggleHeaderRow } from './tableOps'

const cell = (id: string, text: string) => ({ type: 'tableCell', attrs: { id, colspan: 1, rowspan: 1 }, content: [{ type: 'paragraph', attrs: { id: `p-${id}` }, content: [{ type: 'text', text }] }] })
const row = (id: string, texts: string[]) => ({ type: 'tableRow', attrs: { id }, content: texts.map((text, index) => cell(`${id}-${index}`, text)) })

function start(): EditorState {
  const model: DocumentModel = {
    kind: 'document',
    doc: { type: 'doc', content: [{ type: 'table', attrs: { id: 't', widths: [100, 200, 300] }, content: [row('r0', ['a', 'b', 'c']), row('r1', ['d', 'e', 'f'])] }, { type: 'paragraph', attrs: { id: 'after' } }] },
    styles: [],
    defaults: { fontFamily: 'Arial', fontSize: 11, paragraph: {} },
    page: { width: 595, height: 842, margin: { top: 72, right: 72, bottom: 72, left: 72 }, landscape: false },
    headers: [],
    comments: [],
    media: [],
  }
  const result = loadDocument(model, (src) => src)
  if (!result.ok) throw new Error(result.reason)
  const state = EditorState.create({ doc: result.loaded.doc })
  return state.apply(state.tr.setSelection(TextSelection.create(state.doc, 4)))
}

function run(state: EditorState, command: (state: EditorState, dispatch: (tr: Transaction) => void) => boolean): EditorState {
  let next = state
  command(state, (tr) => {
    next = state.apply(tr)
  })
  return next
}

const texts = (state: EditorState): string[][] => {
  const found = tableAt(state)
  const rows: string[][] = []
  found?.node.forEach((r) => {
    const cells: string[] = []
    r.forEach((c) => cells.push(c.textContent))
    rows.push(cells)
  })
  return rows
}

describe('table operations', () => {
  test('inserts a column between two others', () => {
    expect(texts(run(start(), insertColumnAt(1)))[0]).toHaveLength(4)
  })

  test('inserts a row at the end', () => {
    expect(texts(run(start(), insertRowAt(2)))).toHaveLength(3)
  })

  test('moves a column together with its width', () => {
    const state = run(start(), moveColumn(0, 2))
    expect(texts(state)).toEqual([['b', 'c', 'a'], ['e', 'f', 'd']])
    expect(tableAt(state)?.node.attrs.widths).toEqual([200, 300, 100])
  })

  test('moves a row', () => {
    expect(texts(run(start(), moveRow(0, 1)))).toEqual([['d', 'e', 'f'], ['a', 'b', 'c']])
  })

  test('colours the cell with the cursor and marks the first row as header', () => {
    let state = run(start(), setCells({ background: '#d2e3fc' }))
    expect(tableAt(state)?.node.child(0).child(0).attrs.background).toBe('#d2e3fc')
    state = run(state, toggleHeaderRow())
    expect(tableAt(state)?.node.child(0).attrs.header).toBe(true)
  })

  test('selects a whole column or row, and nothing outside the table', () => {
    const marked = (state: EditorState) => selectedCells(state).map(({ node }) => node.textContent)
    expect(marked(run(start(), selectColumn(1)))).toEqual(['b', 'e'])
    expect(marked(run(start(), selectRow(1)))).toEqual(['d', 'e', 'f'])
    expect(selectColumn(3)(start())).toBe(false)
    expect(selectRow(-1)(start())).toBe(false)
  })

  test('sets the widths and the height of one row, never below the least', () => {
    const state = run(run(start(), setWidths([50, 60, 70])), setRowHeight(1, 3))
    expect(tableAt(state)?.node.attrs.widths).toEqual([50, 60, 70])
    expect(tableAt(state)?.node.child(1).attrs.height).toBe(12)
    expect(setRowHeight(2, 20)(state)).toBe(false)
  })

  test('merges two selected cells into one with a column span', () => {
    const state = start()
    const first = tableAt(state)
    const table = first?.pos ?? 0
    const a = state.doc.resolve(table + 2)
    const b = state.doc.resolve(table + 2 + (first?.node.firstChild?.firstChild?.nodeSize ?? 0))
    const selected = state.apply(state.tr.setSelection(new CellSelection(a, b)))
    expect(mergeCells(selected)).toBe(true)
    expect(texts(run(selected, mergeCells))[0]?.length).toBe(2)
  })
})
