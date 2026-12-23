import '../testing/dom'
import { chainCommands } from 'prosemirror-commands'
import { history, undo } from 'prosemirror-history'
import { undoInputRule } from 'prosemirror-inputrules'
import { EditorState, TextSelection } from 'prosemirror-state'
import { EditorView } from 'prosemirror-view'
import { describe, expect, test } from 'vitest'
import { richNodes } from '../blocks/nodes'
import { createSchema } from '../schema'
import { typingRules } from './inputRules'

const context = { lang: 'en', readOnly: false, tocTitle: '', childrenTitle: '', plainCode: 'Plain', children: () => [] }
const schema = createSchema((src) => src, richNodes(context))

function typed(text: string, before = ''): EditorView {
  const paragraph = schema.node('paragraph', { id: 'a' }, before ? schema.text(before) : undefined)
  const doc = schema.node('doc', null, [paragraph])
  const state = EditorState.create({ doc, plugins: [history(), typingRules()], selection: TextSelection.atEnd(doc) })
  const host = document.createElement('div')
  document.body.append(host)
  const view = new EditorView(host, { state })
  for (const char of text) {
    const { from, to } = view.state.selection
    const taken = view.someProp('handleTextInput', (handle) => handle(view, from, to, char, () => view.state.tr.insertText(char, from, to)))
    if (!taken) view.dispatch(view.state.tr.insertText(char, from, to))
  }
  return view
}

const first = (view: EditorView) => view.state.doc.child(0)
const marked = (view: EditorView) => {
  const found: [string, string[]][] = []
  first(view).forEach((node) => found.push([node.text ?? '', node.marks.map((mark) => mark.type.name)]))
  return found
}
const back = (view: EditorView) => {
  chainCommands(undoInputRule, undo)(view.state, view.dispatch)
  return view.state.doc.textContent
}

describe('signs typed at the start of a paragraph', () => {
  test.each([1, 2, 3])('%i hashes make a heading of that level', (level) => {
    const view = typed(`${'#'.repeat(level)} Plan`)

    expect([first(view).type.name, first(view).attrs.level, first(view).attrs.styleId, first(view).textContent]).toEqual(['heading', level, `Heading${level}`, 'Plan'])
  })

  test('one step back gives the hashes back', () => {
    const view = typed('## ')

    expect(back(view)).toBe('## ')
    expect(first(view).type.name).toBe('paragraph')
  })

  test.each(['[] ', '[ ] ', '- [] '])('%s makes a task', (signs) => {
    const view = typed(signs)

    expect([first(view).attrs.list.text, first(view).textContent]).toEqual(['☐', ''])
  })

  test('one step back gives the brackets back', () => {
    const view = typed('[] ')

    expect(back(view)).toBe('[] ')
    expect(first(view).attrs.list).toBeNull()
  })

  test('three backticks make a code block, and one step back returns them', () => {
    const view = typed('```')

    expect(first(view).type.name).toBe('codeBlock')
    expect(back(view)).toBe('```')
    expect(first(view).type.name).toBe('paragraph')
  })

  test('signs in the middle of a line stay', () => {
    expect(first(typed('# ', 'see ')).type.name).toBe('paragraph')
    expect(first(typed('```', 'see ')).type.name).toBe('paragraph')
  })
})

describe('signs around words', () => {
  test('two stars make bold and what follows is plain', () => {
    expect(marked(typed('a **big** day'))).toEqual([['a ', []], ['big', ['bold']], [' day', []]])
  })

  test('one star makes italic', () => {
    expect(marked(typed('*so* it is'))).toEqual([['so', ['italic']], [' it is', []]])
  })

  test('one step back gives the stars back', () => {
    const view = typed('**big**')

    expect(back(view)).toBe('**big**')
    expect(marked(view)).toEqual([['**big**', []]])
  })

  test('stars that are sums or stand alone stay', () => {
    expect(typed('2*3*4 and * x *').state.doc.textContent).toBe('2*3*4 and * x *')
  })
})
