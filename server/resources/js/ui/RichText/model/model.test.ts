import { describe, expect, test } from 'vitest'
import { findIdFixes } from '../plugins/uniqueIds'
import { createSchema } from '../schema'
import { liftUnknown, restoreKept } from './kept'
import { loadDocument } from './load'
import { serializeDocument } from './serialize'
import type { DocumentModel } from './wire'

const model: DocumentModel = {
  kind: 'document',
  doc: {
    type: 'doc',
    content: [
      { type: 'heading', attrs: { id: 'b1', level: 1 }, content: [{ type: 'text', text: 'Titel', marks: [{ type: 'bold' }] }] },
      { type: 'paragraph', attrs: { id: 'b2', align: 'justify', list: { numId: 3, level: 0, kind: 'ordered', format: 'decimal', text: '%1.' } }, content: [{ type: 'text', text: 'Eins' }, { type: 'hardBreak' }, { type: 'text', text: 'zwei', marks: [{ type: 'textStyle', attrs: { color: '#ff0000', fontSize: 14 } }] }] },
      { type: 'opaqueBlock', attrs: { id: 'b3', label: 'Diagramm', ref: 'x1' } },
      { type: 'table', attrs: { id: 't1', widths: [100, 100] }, content: [{ type: 'tableRow', attrs: { id: 't1.r1' }, content: [{ type: 'tableCell', attrs: { id: 't1.r1.c1', colspan: 1, rowspan: 1 }, content: [{ type: 'paragraph', attrs: { id: 'b4' } }] }] }] },
    ],
  },
  styles: [],
  defaults: { fontFamily: 'Arial', fontSize: 11, paragraph: {} },
  page: { width: 595, height: 842, margin: { top: 72, right: 72, bottom: 72, left: 72 }, landscape: false },
  headers: [],
  comments: [],
  media: [],
}

const media = (src: string) => src

describe('document model', () => {
  test('keeps opaque blocks, refs and list attributes through a round trip', () => {
    const result = loadDocument(model, media)
    if (!result.ok) throw new Error(result.reason)
    const { loaded } = result
    const back = serializeDocument(loaded.doc, loaded)
    const opaque = back.doc.content?.find((node) => node.type === 'opaqueBlock')
    expect(opaque?.attrs).toMatchObject({ id: 'b3', label: 'Diagramm', ref: 'x1' })
    const item = back.doc.content?.[1]
    expect(item?.attrs?.list).toMatchObject({ numId: 3, kind: 'ordered' })
    expect(item?.content?.[2]?.marks?.[0]).toEqual({ type: 'textStyle', attrs: { color: '#ff0000', fontFamily: null, fontSize: 14 } })
  })

  test('never writes editor-only attributes', () => {
    const result = loadDocument(model, media)
    if (!result.ok) throw new Error(result.reason)
    const back = serializeDocument(result.loaded.doc, result.loaded)
    const cell = back.doc.content?.[3]?.content?.[0]?.content?.[0]
    expect(cell?.attrs).not.toHaveProperty('colwidth')
  })

  test('refuses a document with unknown node types instead of dropping them', () => {
    const broken: DocumentModel = { ...model, doc: { type: 'doc', content: [{ type: 'mysteryBlock' }] } }
    expect(loadDocument(broken, media).ok).toBe(false)
  })

  test('finds missing and duplicate ids', () => {
    const result = loadDocument(
      { ...model, doc: { type: 'doc', content: [{ type: 'paragraph', attrs: { id: 'a' } }, { type: 'paragraph', attrs: { id: 'a' } }, { type: 'paragraph' }] } },
      media,
    )
    if (!result.ok) throw new Error(result.reason)
    let counter = 0
    const fixes = findIdFixes(result.loaded.doc, () => `n_${counter++}`)
    expect(fixes.map((fix) => fix.id)).toEqual(['n_0', 'n_1'])
  })
})

describe('unknown attributes', () => {
  test('every node and mark type carries invented attributes through load and save', () => {
    const invented = { zz: { deep: [1, 'two', null] }, yy: 'text' }
    const schema = createSchema(media)
    const nodeTypes = Object.keys(schema.nodes).filter((name) => name !== 'text' && name !== 'doc')
    const markTypes = Object.keys(schema.marks)
    expect(nodeTypes.length).toBeGreaterThan(8)
    for (const type of nodeTypes) {
      const node = { type, attrs: { ...invented } }
      const lifted = liftUnknown(schema, node)
      expect(lifted.attrs?.kept).toEqual(invented)
      expect(restoreKept(lifted).attrs).toMatchObject(invented)
      expect(restoreKept(lifted).attrs).not.toHaveProperty('kept')
    }
    for (const type of markTypes) {
      const lifted = liftUnknown(schema, { type: 'text', text: 'x', marks: [{ type, attrs: { ...invented } }] })
      expect(restoreKept(lifted).marks?.[0]?.attrs).toMatchObject(invented)
    }
  })

  test('a whole document keeps unknown attributes after an edit round trip', () => {
    const doc = {
      type: 'doc',
      attrs: { rsid: 'A1' },
      content: [
        { type: 'paragraph', attrs: { id: 'a', zz: 1 }, content: [{ type: 'text', text: 'hi', marks: [{ type: 'bold', attrs: { yy: 2 } }] }] },
        { type: 'table', attrs: { id: 't', zz: 3 }, content: [{ type: 'tableRow', attrs: { zz: 4 }, content: [{ type: 'tableCell', attrs: { zz: 5 }, content: [{ type: 'paragraph', attrs: { id: 'c' } }] }] }] },
      ],
    }
    const result = loadDocument({ ...model, doc }, media)
    if (!result.ok) throw new Error(result.reason)
    const saved = serializeDocument(result.loaded.doc, { styles: [], defaults: result.loaded.defaults, page: result.loaded.page, rest: result.loaded.rest })
    const json = JSON.stringify(saved.doc)
    for (const probe of ['"zz":1', '"yy":2', '"zz":3', '"zz":4', '"zz":5', '"rsid":"A1"']) expect(json).toContain(probe)
    expect(json).not.toContain('"kept"')
  })
})
