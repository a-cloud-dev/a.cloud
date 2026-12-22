import { EditorState, NodeSelection, TextSelection, type Transaction } from 'prosemirror-state'
import { describe, expect, test } from 'vitest'
import { loadDocument } from '../model/load'
import type { DocumentModel } from '../model/wire'
import { insertImageBlock } from './image'

function start(text: string): EditorState {
  const model: DocumentModel = {
    kind: 'document',
    doc: { type: 'doc', content: [{ type: 'paragraph', attrs: { id: 'a' }, content: text ? [{ type: 'text', text }] : [] }] },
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
  return state.apply(state.tr.setSelection(TextSelection.create(state.doc, Math.min(3, state.doc.content.size - 1))))
}

function run(state: EditorState, command: (state: EditorState, dispatch: (tr: Transaction) => void) => boolean): EditorState {
  let next = state
  command(state, (tr) => {
    next = state.apply(tr)
  })
  return next
}

describe('inserting an image', () => {
  test('puts an image after the paragraph instead of inside a word', () => {
    const state = run(start('Hallo Welt'), insertImageBlock('data:x', 100, 50, null))
    expect(state.doc.child(0).textContent).toBe('Hallo Welt')
    expect(state.doc.child(1).firstChild?.type.name).toBe('image')
    expect(state.selection instanceof NodeSelection).toBe(true)
  })

  test('uses an empty paragraph directly', () => {
    const state = run(start(''), insertImageBlock('data:x', 100, 50, null))
    expect(state.doc.childCount).toBe(1)
    expect(state.doc.child(0).firstChild?.type.name).toBe('image')
  })
})
