import '../testing/dom'
import { EditorState, TextSelection } from 'prosemirror-state'
import { Schema } from 'prosemirror-model'
import { EditorView } from 'prosemirror-view'
import { describe, expect, test, vi } from 'vitest'
import { Presence } from './presence'
import { collabPlugins, seedUpdate } from './plugins'
import * as Y from 'yjs'

const schema = new Schema({
  nodes: { doc: { content: 'paragraph+' }, paragraph: { content: 'text*', toDOM: () => ['p', 0] }, text: {} },
})

const content = schema.node('doc', null, [schema.node('paragraph', null, [schema.text('hello')])])

function editor(doc: Y.Doc) {
  const collab = collabPlugins(doc, new Presence(doc, () => undefined))
  const view = new EditorView(document.body.appendChild(document.createElement('div')), {
    state: EditorState.create({ schema, plugins: [...collab.plugins, ...collab.history.plugins] }),
  })
  const type = (at: number, words: string) => view.dispatch(view.state.tr.insertText(words, at))
  const text = () => view.state.doc.textContent
  const undo = () => collab.history.undo(view.state, (tr) => view.dispatch(tr), view)
  return { view, type, text, undo }
}

function pair() {
  const [one, two] = [new Y.Doc(), new Y.Doc()]
  Y.applyUpdate(one, seedUpdate(content))
  Y.applyUpdate(two, Y.encodeStateAsUpdate(one))
  one.on('update', (update: Uint8Array, origin: unknown) => origin !== 'far' && Y.applyUpdate(two, update, 'far'))
  two.on('update', (update: Uint8Array, origin: unknown) => origin !== 'far' && Y.applyUpdate(one, update, 'far'))
  return [editor(one), editor(two)] as const
}

describe('two editors on one text', () => {
  test('typing in the same paragraph shows in both', async () => {
    const [first, second] = pair()

    first.type(1, 'A ')
    second.type(second.text().length + 1, ' B')

    await vi.waitFor(() => expect([first.text(), second.text()]).toEqual(['A hello B', 'A hello B']))
  })

  test('undo takes back only what this editor typed', async () => {
    const [first, second] = pair()
    await vi.waitFor(() => expect(second.text()).toBe('hello'))

    first.type(1, 'mine ')
    second.type(second.text().length + 1, ' theirs')
    first.undo()

    await vi.waitFor(() => expect([first.text(), second.text()]).toEqual(['hello theirs', 'hello theirs']))
  })

  test('two who type at the same place keep their words whole', async () => {
    const [first, second] = pair()
    await vi.waitFor(() => expect(second.text()).toBe('hello'))
    for (const one of [first, second]) one.view.dispatch(one.view.state.tr.setSelection(TextSelection.atEnd(one.view.state.doc)))
    const press = (one: typeof first, letter: string) => one.view.dispatch(one.view.state.tr.insertText(letter))

    for (const [mine, theirs] of [['a', 'x'], ['b', 'y'], ['c', 'z']] as const) {
      press(first, mine)
      press(second, theirs)
    }

    await vi.waitFor(() => expect(first.text()).toBe(second.text()))
    expect(first.text()).toContain('abc')
    expect(first.text()).toContain('xyz')
  })
})
