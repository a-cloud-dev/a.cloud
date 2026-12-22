import type { Node as PmNode } from 'prosemirror-model'
import { Plugin, PluginKey, type Command, type EditorState } from 'prosemirror-state'
import { Decoration, DecorationSet } from 'prosemirror-view'
import { readItems } from '../blocks/nodes'
import styles from '../richtext.module.css'

export type CommentAnchor = { id: number; quote: string; blockId: string | null; active: boolean }

type Heading = { id: string; text: string; level: number }

function headingsOf(doc: PmNode): Heading[] {
  const found: Heading[] = []
  doc.descendants((node) => {
    if (node.type.name !== 'heading') return false
    const text = node.textContent.trim()
    if (text) found.push({ id: String(found.length), text, level: Math.min(3, Number(node.attrs.level) || 1) })
    return false
  })
  return found
}

function same(left: readonly Heading[], right: readonly Heading[]): boolean {
  return left.length === right.length && left.every((item, index) => item.id === right[index]?.id && item.text === right[index]?.text && item.level === right[index]?.level)
}

function tocFixes(state: EditorState) {
  const items = headingsOf(state.doc)
  const tr = state.tr
  state.doc.descendants((node, pos) => {
    if (node.type.name === 'toc' && !same(readItems(node.attrs.items), items)) tr.setNodeMarkup(pos, undefined, { ...node.attrs, items })
    return node.type.name !== 'toc'
  })
  return tr.docChanged ? tr.setMeta('addToHistory', false) : null
}

export const refreshToc: Command = (state, dispatch) => {
  const tr = tocFixes(state)
  if (!tr) return false
  if (dispatch) dispatch(tr)
  return true
}

export function tocPlugin(scrollTo: (ordinal: number) => void): Plugin {
  return new Plugin({
    key: new PluginKey('richToc'),
    appendTransaction: (transactions, _old, state) => (transactions.some((tr) => tr.docChanged) ? tocFixes(state) : null),
    props: {
      handleDOMEvents: {
        click: (_view, event) => {
          const target = event.target
          if (!(target instanceof HTMLElement) || !target.dataset.target) return false
          event.preventDefault()
          scrollTo(Number(target.dataset.target))
          return true
        },
      },
    },
  })
}

export function headingPos(doc: PmNode, ordinal: number): number | null {
  let seen = 0
  let at: number | null = null
  doc.descendants((node, pos) => {
    if (node.type.name !== 'heading') return false
    if (node.textContent.trim()) {
      if (seen === ordinal) at = pos
      seen += 1
    }
    return false
  })
  return at
}

type Chunk = { start: number; text: string }

function chunks(block: PmNode, base: number): Chunk[] {
  const out: Chunk[] = []
  block.forEach((child, offset) => {
    if (child.isText && child.text) out.push({ start: base + offset, text: child.text })
  })
  return out
}

function locate(parts: readonly Chunk[], quote: string): { from: number; to: number } | null {
  const joined = parts.map((part) => part.text).join('')
  const index = joined.indexOf(quote)
  if (index < 0) return null
  const place = (offset: number, end: boolean): number | null => {
    let seen = 0
    for (const part of parts) {
      const next = seen + part.text.length
      if (end ? offset <= next : offset < next) return part.start + offset - seen
      seen = next
    }
    return null
  }
  const from = place(index, false)
  const to = place(index + quote.length, true)
  return from === null || to === null ? null : { from, to }
}

function decorations(doc: PmNode, anchors: readonly CommentAnchor[]): DecorationSet {
  if (anchors.length === 0) return DecorationSet.empty
  const marks: Decoration[] = []
  const blocks: { node: PmNode; pos: number }[] = []
  doc.descendants((node, pos) => {
    if (node.isTextblock) blocks.push({ node, pos })
    return !node.isTextblock
  })
  for (const anchor of anchors) {
    const ordered = [...blocks.filter((block) => block.node.attrs.id === anchor.blockId), ...blocks.filter((block) => block.node.attrs.id !== anchor.blockId)]
    for (const block of ordered) {
      const range = locate(chunks(block.node, block.pos + 1), anchor.quote)
      if (!range) continue
      marks.push(Decoration.inline(range.from, range.to, { class: `${styles.commented} ${anchor.active ? styles.commentedActive : ''}`, 'data-comment': String(anchor.id) }))
      break
    }
  }
  return DecorationSet.create(doc, marks)
}

export function commentPlugin(anchors: () => readonly CommentAnchor[], open: (id: number) => void): Plugin {
  return new Plugin({
    key: new PluginKey('richComments'),
    props: {
      decorations: (state) => decorations(state.doc, anchors()),
      handleDOMEvents: {
        click: (_view, event) => {
          const target = event.target
          if (!(target instanceof HTMLElement)) return false
          const id = target.closest<HTMLElement>('[data-comment]')?.dataset.comment
          if (!id) return false
          open(Number(id))
          return false
        },
      },
    },
  })
}
