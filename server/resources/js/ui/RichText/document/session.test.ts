import { TextSelection } from 'prosemirror-state'
import { expect, test, vi } from 'vitest'
import { insertImageBlock } from '../commands/image'
import { insertText } from '../commands/insert'
import { insertToc } from '../blocks/blocks'
import { richTextLabels } from '../labels'
import type { DocNode } from '../model/wire'
import { DOCUMENT_BYTES } from '@a-cloud/ui/protocol'
import { RichTextSession } from './session'
import { bytesIn } from './size'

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
  expect(session.receive(doc('Good'))).toBeNull()
  expect(shown()).toBe('Good')
})

const written = (text: string): DocNode => ({ type: 'doc', content: [{ type: 'paragraph', attrs: { id: 'n_123456789012', styleId: null, align: null, indent: null, spacing: null, list: null }, content: [{ type: 'text', text }] }] })
const FRAME = bytesIn(written(''))
const filled = (bytes: number): DocNode => written('x'.repeat(bytes - FRAME))

test('the last byte that fits is taken, and the one after it is refused and named', () => {
  const { session, engine, change, refuse } = open(filled(DOCUMENT_BYTES - 1))
  expect(session.excess()).toBe(0)
  engine.exec(insertText('y'))
  expect(bytesIn(change.mock.calls[0]?.[0] ?? null)).toBe(DOCUMENT_BYTES)
  expect(refuse).not.toHaveBeenCalled()

  engine.exec(insertText('z'))
  expect(refuse).toHaveBeenCalledWith('tooLarge')
  expect(change).toHaveBeenCalledTimes(1)
})

test('a letter counts as many bytes as the server counts', () => {
  const { engine, refuse } = open(filled(DOCUMENT_BYTES - 1))
  engine.exec(insertText('ü'))
  expect(refuse).toHaveBeenCalledWith('tooLarge')
})

test('a text above the limit opens, says how much is too much, is shortened and does not grow', () => {
  const { session, engine, change, refuse } = open(filled(DOCUMENT_BYTES + 700_000))
  const told = vi.fn<() => void>()
  session.watch(told)
  expect([session.problem, session.excess()]).toEqual([null, 700_000])

  engine.exec(insertText('y'))
  expect(refuse).toHaveBeenCalledWith('tooLarge')
  expect(change).not.toHaveBeenCalled()

  engine.exec((state, dispatch) => {
    dispatch?.(state.tr.delete(1, 700_001))
    return true
  })
  expect([session.excess(), told.mock.calls.length]).toEqual([0, 1])
  expect(bytesIn(change.mock.calls[0]?.[0] ?? null)).toBe(DOCUMENT_BYTES)
})

test('a longer text from outside is shown, and one with room says nothing', () => {
  const { session, shown } = open(doc('Old'))
  expect(session.excess()).toBeNull()
  expect(session.receive(filled(DOCUMENT_BYTES + 5))).toBeNull()
  expect([shown().length, session.excess()]).toEqual([DOCUMENT_BYTES + 5 - FRAME, 5])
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
