import { afterEach, expect, test } from 'vitest'
import * as Y from 'yjs'
import { richTextLabels } from '../labels'
import { validateDocument } from '../document/validate'
import type { DocMark, DocNode } from '../model/wire'
import { createLiveText, type LiveText } from './live'
import { TestRoom } from './testing/testRoom'

const labels = richTextLabels((key) => key)
let opened: LiveText[] = []
let names = 0

const words = (text: string, ...marks: DocMark[]): DocNode => ({ type: 'text', text, ...(marks.length > 0 && { marks }) })
const paragraph = (...content: DocNode[]): DocNode => ({ type: 'paragraph', content })
const RICH: DocNode = {
  type: 'doc',
  content: [
    { ...paragraph(words('Tide tables')), attrs: { styleId: 'Heading2', align: 'center' } },
    paragraph(words('High water '), words('at noon', { type: 'bold' }, { type: 'italic' }), words(' see', { type: 'link', attrs: { href: 'https://example.org' } }), words(' red', { type: 'textStyle', attrs: { color: '#ff0000', fontSize: 14 } })),
    { ...paragraph(words('one')), attrs: { list: { numId: 1, level: 0, kind: 'bullet', format: 'bullet', text: '' } } },
    { type: 'panel', attrs: { kind: 'info' }, content: [paragraph(words('inside'))] },
    { type: 'table', attrs: { widths: [200, 200] }, content: [{ type: 'tableRow', content: [{ type: 'tableCell', content: [paragraph(words('cell'))] }, { type: 'tableCell', content: [paragraph(words('next'))] }] }] },
  ],
}

const wait = (ms = 60) => new Promise((resolve) => setTimeout(resolve, ms))

async function enter(room: TestRoom, value: DocNode | null, { write = true, shown = true } = {}) {
  const told: (DocNode | null)[] = []
  const live = createLiveText({ place: 'draft/1', join: room.join(`m${++names}`, write), value: () => value, labels: () => labels, onSave: (next) => told.push(next), onRefused: () => undefined, newName: () => `b${++names}` })
  opened = [...opened, live]
  live.collab.start()
  await wait()
  const editor = live.open()
  if (shown) editor.text.rich?.engine.attach(document.body.appendChild(document.createElement('div')))
  await wait()
  const type = (typed: string) => {
    const paragraph = new Y.XmlElement('paragraph')
    paragraph.insert(0, [new Y.XmlText(typed)])
    const body = live.collab.doc.getXmlFragment('body')
    body.insert(body.length, [paragraph])
  }
  return { live, told, type, value: async () => (await live.flush()).value }
}

afterEach(() => {
  opened.forEach((live) => live.stop())
  opened = []
})

test('the sample text is one the editor takes', () => {
  expect(validateDocument(RICH).ok).toBe(true)
})

test('an app with the text of the room hears nothing on joining', async () => {
  const room = new TestRoom()
  const first = await enter(room, RICH)
  const text = await first.value()
  first.live.stop()
  await wait()

  const again = await enter(room, RICH)
  const stored = await enter(room, text)

  expect(JSON.stringify(text)).toContain('Tide tables')
  expect([again.told, stored.told]).toEqual([[], []])
})

test('an app that missed the last words hears them once after joining', async () => {
  const room = new TestRoom()
  const first = await enter(room, RICH)
  first.type('last words')
  first.live.stop()
  await wait()

  const next = await enter(room, RICH)
  const text = next.told[0] ?? null
  next.live.stop()
  await wait()
  const after = await enter(room, text)

  expect(next.told).toHaveLength(1)
  expect(JSON.stringify(text)).toContain('last words')
  expect(after.told).toEqual([])
})

test('the one through whom the app hears of last words has stored them', async () => {
  const room = new TestRoom()
  const first = await enter(room, RICH)
  first.type('last words')
  first.live.stop()
  await wait()
  const before = room.snapshotBy

  const next = await enter(room, RICH)

  expect(next.told).toHaveLength(1)
  expect(room.snapshotBy).not.toBe(before)
  expect(room.snapshotAt).toBe(room.version)
})

test('somebody who may only read tells the app nothing', async () => {
  const room = new TestRoom()
  const first = await enter(room, RICH)
  first.type('last words')
  first.live.stop()
  await wait()

  expect((await enter(room, RICH, { write: false })).told).toEqual([])
})

test('storing now answers with the text and tells the app before', async () => {
  const room = new TestRoom()
  const first = await enter(room, null)
  first.type('last words')

  const { stored, value } = await first.live.flush()

  expect(stored).toBe(true)
  expect(JSON.stringify(value)).toContain('last words')
  expect(first.told).toHaveLength(1)
})

test('an editor that is not on the screen yet never tells the app of an empty text', async () => {
  const room = new TestRoom()
  const first = await enter(room, RICH)
  first.type('last words')
  first.live.stop()
  await wait()

  const next = await enter(room, RICH, { shown: false })

  expect(next.told.map((text) => JSON.stringify(text))).toEqual([expect.stringContaining('Tide tables')])
})
