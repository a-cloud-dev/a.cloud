import { EditorState, TextSelection, type Transaction } from 'prosemirror-state'
import { describe, expect, test } from 'vitest'
import { toggleList } from '../commands/lists'
import { enterCommand } from './keymap'
import { loadDocument } from '../model/load'
import { uniqueIds } from '../plugins/uniqueIds'
import type { DocumentModel } from '../model/wire'

const model: DocumentModel = {
  kind: 'document',
  doc: { type: 'doc', content: [{ type: 'paragraph', attrs: { id: 'a' }, content: [{ type: 'text', text: 'Eins' }] }, { type: 'paragraph', attrs: { id: 'b' }, content: [{ type: 'text', text: 'Zwei' }] }] },
  styles: [],
  defaults: { fontFamily: 'Arial', fontSize: 11, paragraph: {} },
  page: { width: 595, height: 842, margin: { top: 72, right: 72, bottom: 72, left: 72 }, landscape: false },
  headers: [],
  comments: [],
  media: [],
}

function start(): EditorState {
  const result = loadDocument(model, (src) => src)
  if (!result.ok) throw new Error(result.reason)
  const state = EditorState.create({ doc: result.loaded.doc, plugins: [uniqueIds] })
  return state.apply(state.tr.setSelection(TextSelection.atEnd(state.doc)))
}

function run(state: EditorState, command: (state: EditorState, dispatch: (tr: Transaction) => void) => boolean): EditorState {
  let next = state
  command(state, (tr) => {
    next = state.apply(tr)
  })
  return next
}

describe('editing commands', () => {
  test('Enter in a list item creates a new item and a second Enter on the empty item leaves the list', () => {
    let state = run(start(), toggleList('ordered'))
    state = run(state, enterCommand)
    expect(state.doc.childCount).toBe(3)
    expect(state.doc.child(2).attrs.list).not.toBeNull()
    state = run(state, enterCommand)
    expect(state.doc.childCount).toBe(3)
    expect(state.doc.child(2).attrs.list).toBeNull()
  })

  test('a split paragraph gets a fresh unique id', () => {
    const state = run(start(), enterCommand)
    const ids = [0, 1, 2].map((index) => state.doc.child(index).attrs.id)
    expect(new Set(ids).size).toBe(3)
  })
})
