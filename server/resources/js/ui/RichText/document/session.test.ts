import { TextSelection } from 'prosemirror-state'
import { expect, test, vi } from 'vitest'
import { insertImageBlock } from '../commands/image'
import { insertText } from '../commands/insert'
import { insertToc } from '../blocks/blocks'
import { richTextLabels } from '../labels'
import type { DocNode } from '../model/wire'
import { MAX_CHARACTERS } from './limits'
import { RichTextSession } from './session'

const doc = (text: string): DocNode => ({ type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text }] }] })

function open(value: DocNode | null) {
  const change = vi.fn<(value: DocNode | null) => void>()
  const refuse = vi.fn<(problem: string) => void>()
  const session = new RichTextSession({ value, readOnly: false, labels: richTextLabels((key) => key), lang: 'en', onNavigate: () => undefined })
  session.listen({ change, refuse })
  const engine = session.rich?.engine
  if (!engine) throw new Error('no engine')
  engine.exec((state, dispatch) => {
    dispatch?.(state.tr.setSelection(TextSelection.atEnd(state.doc)))
    return true
  })
  return { session, engine, change, refuse, shown: () => engine.getState().doc.textContent, sent: (index: number) => change.mock.calls[index]?.[0] ?? null }
}

test('typing reports the document, emptying it reports null', () => {
  const { engine, sent, change } = open(doc('Plan'))
  engine.exec(insertText('!'))
  expect(sent(0)?.content?.[0]?.content).toEqual([{ type: 'text', text: 'Plan!' }])
  engine.exec((state, dispatch) => {
    dispatch?.(state.tr.delete(1, state.doc.content.size - 1))
    return true
  })
  expect(change.mock.calls).toHaveLength(2)
  expect(change.mock.calls[1]?.[0]).toBeNull()
})

test('late copies of what was typed never overwrite newer typing', () => {
  const { session, engine, sent, shown } = open(null)
  engine.exec(insertText('a'))
  engine.exec(insertText('b'))
  session.receive(JSON.parse(JSON.stringify(sent(0))))
  expect(shown()).toBe('ab')
  engine.exec(insertText('c'))
  session.receive(JSON.parse(JSON.stringify(sent(1))))
  session.receive(JSON.parse(JSON.stringify(sent(2))))
  expect(shown()).toBe('abc')
})

test('a value from outside replaces the text without a report and without an undo step', () => {
  const { session, engine, change, shown } = open(doc('Old'))
  expect(session.receive(doc('New'))).toBeNull()
  expect(shown()).toBe('New')
  engine.undo()
  expect(shown()).toBe('New')
  expect(session.receive(null)).toBeNull()
  expect(shown()).toBe('')
  expect(change).not.toHaveBeenCalled()
})

test('a broken value from outside is named and the next good one is shown', () => {
  const { session, shown } = open(doc('Old'))
  expect(session.receive({ type: 'doc', content: [{ type: 'script' }] })).toBe('invalid')
  expect(session.receive({ type: 'doc', content: [{ type: 'tableRow' }] })).toBe('invalid')
  expect(session.receive(doc('x'.repeat(MAX_CHARACTERS + 1)))).toBe('tooLarge')
  expect(session.receive(doc('Good'))).toBeNull()
  expect(shown()).toBe('Good')
})

test('an edit beyond the limits is refused and named', () => {
  const { engine, change, refuse, shown } = open(doc('x'.repeat(MAX_CHARACTERS)))
  engine.exec(insertText('y'))
  expect(shown()).toHaveLength(MAX_CHARACTERS)
  expect(refuse).toHaveBeenCalledWith('tooLarge')
  expect(change).not.toHaveBeenCalled()
})

test('everything reported can be opened again', () => {
  const { session, engine, change } = open({ type: 'doc', content: [{ type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: 'Goals' }] }, { type: 'paragraph' }] })
  engine.exec(insertToc())
  engine.exec(insertImageBlock('uploads/7', 40, 30, 'Plan'))
  const last = change.mock.calls.at(-1)?.[0] ?? null
  expect(JSON.stringify(last)).toContain('uploads/7')
  expect(session.receive(JSON.parse(JSON.stringify(last)))).toBeNull()
  expect(open(last).session.problem).toBeNull()
})
