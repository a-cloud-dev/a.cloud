import type { Node as PmNode } from 'prosemirror-model'
import type { DocComment } from '../model/wire'

type CommentRange = { from: number; to: number }

function anchorOf(node: PmNode): { id: string; edge: 'start' | 'end' } | null {
  const id = node.attrs.commentId
  if (typeof id !== 'string' || id === '') return null
  if (node.type.name === 'commentAnchor') return { id, edge: node.attrs.edge === 'end' ? 'end' : 'start' }
  if (node.type.name === 'opaqueInline' && node.attrs.label === 'commentRangeStart') return { id, edge: 'start' }
  if (node.type.name === 'opaqueInline' && node.attrs.label === 'commentRangeEnd') return { id, edge: 'end' }
  return null
}

export function commentRanges(doc: PmNode): Map<string, CommentRange> {
  const starts = new Map<string, number>()
  const out = new Map<string, CommentRange>()
  doc.descendants((node, pos) => {
    const anchor = anchorOf(node)
    if (!anchor) return true
    if (anchor.edge === 'start') starts.set(anchor.id, pos + node.nodeSize)
    else {
      const from = starts.get(anchor.id)
      if (from !== undefined) out.set(anchor.id, { from, to: Math.max(from, pos) })
    }
    return false
  })
  return out
}

function isComment(value: unknown): value is DocComment {
  return typeof value === 'object' && value !== null && 'id' in value && typeof value.id === 'string'
}

const checked = new WeakMap<object, DocComment[]>()

const NONE: DocComment[] = []

export function docComments(doc: PmNode): DocComment[] {
  const value: unknown = doc.attrs.comments
  if (!Array.isArray(value)) return NONE
  const known = checked.get(value)
  if (known) return known
  const list = value.filter(isComment)
  checked.set(value, list)
  return list
}
