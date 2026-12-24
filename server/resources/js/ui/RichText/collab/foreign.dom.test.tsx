import { describe, expect, test, vi } from 'vitest'
import { prosemirrorToYXmlFragment } from 'y-prosemirror'
import * as Y from 'yjs'
import { DOCUMENT_BYTES } from '@a-cloud/ui/protocol'
import { validateDocument } from '../document/validate'
import { richTextLabels } from '../labels'
import type { DocNode } from '../model/wire'
import { createLiveText } from './live'
import { inPieces } from './wire'

const EVIL = '100pt;position:fixed;top:0;left:0'
const labels = richTextLabels((key) => key)
const hostile = [EVIL, 'javascript:alert(1)']

async function sharedWith() {
  const saved: (DocNode | null)[] = []
  let deliver: (doc: Y.Doc) => void = () => undefined
  const live = createLiveText({
    place: 'text',
    join: (listen) => {
      deliver = (doc) =>
        listen({ t: 'joined', member: 'me', version: 1, write: true, snapshot: null, ops: inPieces(Y.encodeStateAsUpdate(doc), 'far').map((data) => ({ seq: 1, batch: 'far', data })) })
      let version = 1
      const outcome = 'stored' as const
      const send = async (_: number, ops: readonly string[], batch: string) => {
        const seq = (version += 1)
        queueMicrotask(() => listen({ t: 'ops', ops: ops.map((data) => ({ seq, batch, data })) }))
        return { outcome, version: seq }
      }
      return { send, presence: async () => undefined, hurry: () => undefined, snapshot: async () => true, leave: () => undefined }
    },
    value: () => null,
    labels: () => labels,
    onSave: (value) => saved.push(value),
    onRefused: () => undefined,
    newName: () => 'name',
  })
  live.collab.start()
  const editor = live.open()
  const rich = editor.text.rich
  if (!rich) throw new Error('no editor')
  const host = document.body.appendChild(document.createElement('div'))
  rich.engine.attach(host)
  await new Promise((resolve) => setTimeout(resolve, 10))
  return { live, editor, engine: rich.engine, host, saved, deliver: (doc: Y.Doc) => deliver(doc) }
}

function foreign(schema: ReturnType<Awaited<ReturnType<typeof sharedWith>>['engine']['getState']>['schema']): Y.Doc {
  const link = schema.marks.link?.create({ href: 'javascript:alert(1)' })
  const style = schema.marks.textStyle?.create({ color: EVIL, fontFamily: "a\\';position:fixed;\\", fontSize: EVIL })
  const highlight = schema.marks.highlight?.create({ color: EVIL })
  if (!link || !style || !highlight) throw new Error('marks')
  const paragraph = (words: string, attrs: object = {}, marks = [link]) => schema.node('paragraph', attrs, [schema.text(words, marks)])
  const border = { top: { style: 'single', width: EVIL, color: EVIL }, left: { style: 'constructor', width: 1, color: '#000000' } }
  const content = schema.node('doc', null, [
    paragraph('linked words', { indent: { left: EVIL }, spacing: { before: EVIL, line: EVIL } }),
    paragraph('coloured words', {}, [style, highlight]),
    schema.node('paragraph', null, [schema.node('image', { src: 'data:image/png;base64,aGk=', width: EVIL, height: EVIL, wrap: 'left', margin: { left: EVIL, top: EVIL } })]),
    schema.node('table', { widths: [EVIL, 40], borders: border }, [
      schema.node('tableRow', { height: EVIL }, [schema.node('tableCell', { background: EVIL, vAlign: EVIL, borders: border }, [paragraph('cell words')])]),
    ]),
  ])
  const doc = new Y.Doc()
  doc.getMap('meta').set('epoch', 'theirs')
  prosemirrorToYXmlFragment(content, doc.getXmlFragment('body'))
  return doc
}

const drawnValues = (host: Element) => [...host.querySelectorAll('[style],[href],[src]')].flatMap((element) => ['style', 'href', 'src'].map((name) => element.getAttribute(name) ?? ''))

describe('what another person wrote into the shared text', () => {
  test('is drawn without their styles and script links', async () => {
    const { live, engine, host, deliver } = await sharedWith()

    deliver(foreign(engine.getState().schema))

    expect(host.textContent).toContain('cell words')
    const drawn = drawnValues(host).join(' ')
    for (const bad of [...hostile, 'position', 'function', 'NaN']) expect(drawn).not.toContain(bad)
    live.stop()
  })

  test('is saved with every word and nothing invalid', async () => {
    const { live, engine, saved, deliver } = await sharedWith()

    deliver(foreign(engine.getState().schema))
    await vi.waitFor(() => expect(saved).toHaveLength(1), { timeout: 15_000 })

    expect(validateDocument(saved[0]).ok).toBe(true)
    const text = JSON.stringify(saved[0])
    for (const words of ['linked words', 'coloured words', 'cell words']) expect(text).toContain(words)
    for (const bad of hostile) expect(text).not.toContain(bad)
    live.stop()
  })

  test('does not stop anyone else from typing', async () => {
    const { live, engine, deliver } = await sharedWith()
    deliver(foreign(engine.getState().schema))

    engine.getView()?.dispatch(engine.getState().tr.insertText('mine ', 1))

    expect(engine.getState().doc.textContent).toContain('mine linked words')
    live.stop()
  })

  test('that is too long opens, says so, is not lost, and is saved once it is shorter', async () => {
    const { live, editor, engine, saved, deliver } = await sharedWith()
    const doc = foreign(engine.getState().schema)
    const huge = new Y.XmlElement('paragraph')
    huge.insert(0, [new Y.XmlText('x'.repeat(DOCUMENT_BYTES))])
    doc.getXmlFragment('body').insert(0, [huge])

    deliver(doc)
    await vi.waitFor(() => expect(editor.text.excess()).toBeGreaterThan(0), { timeout: 15_000 })
    expect(await live.flush()).toMatchObject({ stored: false })
    expect(saved).toEqual([])

    engine.getView()?.dispatch(engine.getState().tr.delete(1, 60_000))
    expect(await live.flush()).toMatchObject({ stored: true })
    expect(JSON.stringify(saved.at(-1))).toContain('cell words')
    live.stop()
  })
})
