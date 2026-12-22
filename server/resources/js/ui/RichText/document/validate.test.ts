import { describe, expect, test } from 'vitest'
import { compactModel } from '../engine/compact'
import type { DocMark, DocNode } from '../model/wire'
import { richNodes } from '../blocks/nodes'
import { createSchema } from '../schema'
import { MAX_CHARACTERS, MAX_DEPTH, MAX_LIST_ITEMS, MAX_NODES, MAX_SPAN, MAX_TABLE_CELLS } from './limits'
import { MARK_FIELDS, NODE_FIELDS } from './schema'
import { validateDocument } from './validate'

const doc = (...content: DocNode[]): DocNode => ({ type: 'doc', content })
const paragraph = (text: string, marks?: DocMark[]): DocNode => ({ type: 'paragraph', content: [{ type: 'text', text, ...(marks ? { marks } : {}) }] })
const verdict = (value: unknown) => {
  const result = validateDocument(value)
  return result.ok ? 'ok' : result.problem
}
const nested = (depth: number): DocNode => {
  let inner: DocNode = { type: 'paragraph' }
  for (let level = 1; level < depth; level += 1) inner = { type: 'panel', attrs: { kind: 'info' }, content: [inner] }
  return doc(inner)
}

describe('the document schema', () => {
  const schema = createSchema((src) => src, richNodes({ lang: 'en', readOnly: false, tocTitle: '', childrenTitle: '', plainCode: '', children: () => [] }))

  test('names only nodes, marks and attributes the editor knows', () => {
    for (const [type, fields] of Object.entries(NODE_FIELDS)) for (const name of Object.keys(fields)) expect(schema.nodes[type]?.spec.attrs, `${type}.${name}`).toHaveProperty(name)
    for (const [type, fields] of Object.entries(MARK_FIELDS)) for (const name of Object.keys(fields)) expect(schema.marks[type]?.spec.attrs, `${type}.${name}`).toHaveProperty(name)
  })

  test('accepts the default attributes of every node a person can insert', () => {
    for (const type of ['panel', 'expand', 'codeBlock', 'toc', 'status', 'mention', 'due', 'fileEmbed', 'issueEmbed', 'pageBreak', 'image', 'tableRow', 'tableCell']) {
      const specs = Object.entries(schema.nodes[type]?.spec.attrs ?? {}).filter(([name]) => name !== 'kept' && name !== 'colwidth')
      const attrs = Object.fromEntries(specs.map(([name, spec]) => [name, spec.default]))
      expect(verdict({ type: 'doc', content: [{ type, attrs }] }), type).toBe('ok')
    }
  })

  test('accepts the empty document', () => {
    expect(verdict(compactModel(null).doc)).toBe('ok')
  })
})

describe('refused documents', () => {
  test.each([
    ['a string', 'text'],
    ['no document', { type: 'paragraph' }],
    ['an unknown node', doc({ type: 'script' })],
    ['a node named like an object method', doc({ type: 'constructor' })],
    ['a node of office files', doc({ type: 'opaqueBlock', attrs: { ref: 'x' } })],
    ['an unknown attribute', doc({ type: 'paragraph', attrs: { onclick: 'x' } })],
    ['an unknown key', { ...doc(paragraph('a')), html: '<b>' }],
    ['an unknown mark', doc(paragraph('a', [{ type: 'comment' }]))],
    ['an empty text', doc(paragraph(''))],
    ['text on a paragraph', doc({ type: 'paragraph', text: 'a' })],
    ['a script link', doc(paragraph('a', [{ type: 'link', attrs: { href: 'javascript:alert(1)' } }]))],
    ['a script embed', doc({ type: 'fileEmbed', attrs: { href: ' JavaScript:alert(1)' } })],
    ['a protocol-relative link', doc(paragraph('a', [{ type: 'link', attrs: { href: '//evil.example' } }]))],
    ['css in a colour', doc(paragraph('a', [{ type: 'highlight', attrs: { color: 'red;background:url(//evil.example)' } }]))],
    ['css in a font', doc(paragraph('a', [{ type: 'textStyle', attrs: { fontFamily: "x';background:url(//evil.example)" } }]))],
    ['css in an image size', doc({ type: 'paragraph', content: [{ type: 'image', attrs: { src: 'a', width: '1pt;position:fixed' } }] })],
    ['an endless width', doc({ type: 'table', attrs: { widths: [Number.POSITIVE_INFINITY] } })],
    ['an enormous cell', doc({ type: 'tableCell', attrs: { colspan: 1_000_000 } })],
  ])('%s', (_name, value) => {
    expect(verdict(value)).toBe('invalid')
  })
})

describe('limits', () => {
  test('nodes', () => {
    const many = (count: number) => doc(...Array.from({ length: count }, (): DocNode => ({ type: 'paragraph' })))
    expect(verdict(many(MAX_NODES - 1))).toBe('ok')
    expect(verdict(many(MAX_NODES))).toBe('tooLarge')
  })

  test('depth, also far beyond what the stack holds', () => {
    expect(verdict(nested(MAX_DEPTH))).toBe('ok')
    expect(verdict(nested(MAX_DEPTH + 1))).toBe('tooLarge')
    expect(verdict(nested(100_000))).toBe('tooLarge')
  })

  test('characters in text and in attributes', () => {
    expect(verdict(doc(paragraph('a'.repeat(MAX_CHARACTERS))))).toBe('ok')
    expect(verdict(doc(paragraph('a'.repeat(MAX_CHARACTERS + 1))))).toBe('tooLarge')
    expect(verdict(doc({ type: 'paragraph', content: [{ type: 'status', attrs: { text: 'a'.repeat(MAX_CHARACTERS), color: 'grey' } }] }))).toBe('tooLarge')
  })
})

describe('numbers, lists and tables', () => {
  const cell = (attrs: Record<string, number> = {}): DocNode => ({ type: 'tableCell', attrs, content: [{ type: 'paragraph' }] })
  const table = (rows: number, cells: () => DocNode[]) => doc({ type: 'table', content: Array.from({ length: rows }, (): DocNode => ({ type: 'tableRow', content: cells() })) })

  test('lists are capped', () => {
    const widths = (count: number) => doc({ type: 'table', attrs: { widths: Array.from({ length: count }, () => 1) } })
    const toc = (count: number) => doc({ type: 'toc', attrs: { items: Array.from({ length: count }, () => ({ id: 'a', text: 'b', level: 1 })) } })
    expect(verdict(widths(MAX_SPAN))).toBe('ok')
    expect(verdict(widths(MAX_SPAN + 1))).toBe('invalid')
    expect(verdict(toc(MAX_LIST_ITEMS))).toBe('ok')
    expect(verdict(toc(MAX_LIST_ITEMS + 1))).toBe('invalid')
  })

  test('numbers count like characters', () => {
    const almost = paragraph('a'.repeat(MAX_CHARACTERS - 3))
    expect(verdict(doc(almost, { type: 'table', attrs: { widths: [1, 1, 1] } }))).toBe('ok')
    expect(verdict(doc(almost, { type: 'table', attrs: { widths: [1000, 1000] } }))).toBe('tooLarge')
  })

  test('a table is limited by its grid, spans included', () => {
    const rows = MAX_TABLE_CELLS / MAX_SPAN
    const full = () => Array.from({ length: MAX_SPAN }, () => cell())
    expect(verdict(table(rows, full))).toBe('ok')
    expect(verdict(table(rows + 1, full))).toBe('tooLarge')
    expect(verdict(table(rows + 1, () => [cell({ colspan: MAX_SPAN })]))).toBe('tooLarge')
    const staircase = doc({ type: 'table', content: Array.from({ length: MAX_SPAN }, (): DocNode => ({ type: 'tableRow', content: [cell({ rowspan: MAX_SPAN }), cell({ rowspan: MAX_SPAN })] })) })
    expect(verdict(staircase)).toBe('tooLarge')
  })

  test('deep nesting inside attributes is invalid, not a crash', () => {
    let deep: unknown = 'a'
    for (let level = 0; level < 100_000; level += 1) deep = [deep]
    expect(verdict({ type: 'doc', content: [{ type: 'toc', attrs: { items: deep } }] })).toBe('invalid')
    expect(verdict({ type: 'doc', content: [{ type: 'paragraph', attrs: { indent: deep } }] })).toBe('invalid')
  })
})
