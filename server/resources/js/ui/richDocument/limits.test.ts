import { expect, test } from 'vitest'
import { bounded } from './limits'
import type { RichBlock } from './types'

const line = (text: string): RichBlock => ({ kind: 'paragraph', spans: [{ text }] })
const table = (...cells: RichBlock[][]): RichBlock => ({ kind: 'table', table: { rows: [cells.map((blocks) => ({ blocks }))] } })
const LOOSE = { depth: 3, pieces: 100, characters: 100 }

function texts(blocks: readonly RichBlock[]): string[] {
  return blocks.flatMap((block) => [...(block.spans ?? []).map((span) => span.text), ...texts((block.table?.rows ?? []).flat().flatMap((cell) => [...cell.blocks]))])
}

test('a document within the limits comes out as it went in', () => {
  const blocks = [line('one'), table([line('two')], [line('three')])]
  const result = bounded(blocks, LOOSE)
  expect(result.cut).toBe(false)
  expect(texts(result.blocks)).toEqual(['one', 'two', 'three'])
})

test('a table below the deepest level gives its text in reading order', () => {
  const deep = table([line('a')], [table([line('b')], [line('c')]), line('d')])
  const result = bounded([table([deep])], { ...LOOSE, depth: 1 })
  expect(result.cut).toBe(false)
  expect(texts(result.blocks)).toEqual(['a', 'b', 'c', 'd'])
})

test('too many pieces and too much text both end the document', () => {
  expect(bounded(Array.from({ length: 200 }, () => line('x')), LOOSE)).toMatchObject({ cut: true })
  const long = bounded([line('x'.repeat(99)), line('yz'), line('after')], LOOSE)
  expect(long.cut).toBe(true)
  expect(texts(long.blocks).join('')).toBe(`${'x'.repeat(99)}y`)
})
