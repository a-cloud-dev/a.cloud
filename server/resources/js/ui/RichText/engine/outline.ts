import type { Node as PmNode } from 'prosemirror-model'

export type OutlineEntry = { pos: number; level: number; text: string }

export function computeOutline(doc: PmNode): OutlineEntry[] {
  const entries: OutlineEntry[] = []
  doc.forEach((node, offset) => {
    if (node.type.name !== 'heading') return
    const text = node.textContent.trim()
    if (text.length > 0) entries.push({ pos: offset, level: Number(node.attrs.level) || 1, text })
  })
  return entries
}

export function sameOutline(a: readonly OutlineEntry[], b: readonly OutlineEntry[]): boolean {
  return a.length === b.length && a.every((entry, index) => entry.pos === b[index]?.pos && entry.level === b[index]?.level && entry.text === b[index]?.text)
}
