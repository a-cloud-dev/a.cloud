import { EditorState, TextSelection, type Transaction } from 'prosemirror-state'
import { describe, expect, test } from 'vitest'
import { loadDocument } from '../model/load'
import type { DocumentModel } from '../model/wire'
import { toggle } from './marks'

const paragraph = (text: string, bold: boolean) => ({ type: 'paragraph', attrs: { id: text }, content: [{ type: 'text', text, ...(bold ? { marks: [{ type: 'bold' }] } : {}) }] })

function stateWith(content: ReturnType<typeof paragraph>[], cursor: number): EditorState {
  const model: DocumentModel = {
    kind: 'document',
    doc: { type: 'doc', content },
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
  return state.apply(state.tr.setSelection(TextSelection.create(state.doc, cursor)))
}

function run(state: EditorState, command: (state: EditorState, dispatch: (tr: Transaction) => void) => boolean): EditorState {
  let next = state
  command(state, (tr) => {
    next = state.apply(tr)
  })
  return next
}

function typed(state: EditorState, text: string): EditorState {
  return state.apply(state.tr.insertText(text))
}

function boldAt(state: EditorState, from: number, to: number): boolean[] {
  const result: boolean[] = []
  state.doc.nodesBetween(from, to, (node) => {
    if (node.isText) result.push(node.marks.some((mark) => mark.type.name === 'bold'))
  })
  return result
}

describe('toggling a mark with a collapsed cursor', () => {
  test('in plain text it affects only what is typed next', () => {
    let state = stateWith([paragraph('Hallo Welt', false)], 7)
    state = run(state, toggle('bold'))
    state = typed(state, 'neu')
    expect(state.doc.textContent).toBe('Hallo neuWelt')
    expect(boldAt(state, 1, 14)).toEqual([false, true, false])
  })

  test('in bold text it turns bold off only for what is typed next', () => {
    let state = stateWith([paragraph('Hallo Welt', true)], 7)
    state = run(state, toggle('bold'))
    state = typed(state, 'neu')
    expect(boldAt(state, 1, 14)).toEqual([true, false, true])
  })

  test('toggling twice returns to the original, and the rest of the paragraph never changes', () => {
    let state = stateWith([paragraph('Hallo Welt', true)], 7)
    state = run(state, toggle('bold'))
    state = run(state, toggle('bold'))
    state = typed(state, 'x')
    expect(boldAt(state, 1, 12)).toEqual([true])
  })
})
