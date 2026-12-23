import type { RichBlock } from './types'

export type Segment = { quoted: boolean; blocks: RichBlock[] }

export function segments(blocks: readonly RichBlock[], folding: boolean): Segment[] {
  const found: Segment[] = []
  for (const block of blocks) {
    const quoted = folding && (block.quote ?? 0) > 0
    const last = found.at(-1)
    if (last && last.quoted === quoted) last.blocks.push(block)
    else found.push({ quoted, blocks: [block] })
  }
  return found
}
