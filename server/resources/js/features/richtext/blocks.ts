import { Fragment, type Node as PmNode, type NodeType, type Schema } from 'prosemirror-model'
import { TextSelection, type Command } from 'prosemirror-state'
import type { PanelKind, StatusColor } from './context'

function node(schema: Schema, name: string): NodeType | null {
  return schema.nodes[name] ?? null
}

function paragraph(schema: Schema, text = ''): PmNode | null {
  const type = node(schema, 'paragraph')
  return type ? type.create(null, text ? schema.text(text) : undefined) : null
}

function insertTop(blocks: readonly PmNode[], cursor: 'inside' | 'after'): Command {
  return (state, dispatch) => {
    if (dispatch) {
      const { $from } = state.selection
      const emptyHere = $from.depth === 1 && $from.parent.isTextblock && $from.parent.content.size === 0
      const at = emptyHere ? $from.before(1) : $from.after(Math.min(1, $from.depth))
      const tail = state.doc.childCount === 0 || (emptyHere ? $from.index(0) === state.doc.childCount - 1 : $from.indexAfter(0) === state.doc.childCount) ? paragraph(state.schema) : null
      const content = Fragment.from([...blocks, ...(tail ? [tail] : [])])
      const tr = emptyHere ? state.tr.replaceWith(at, $from.after(1), content) : state.tr.insert(at, content)
      const target = cursor === 'inside' ? at + 1 : at + blocks.reduce((sum, block) => sum + block.nodeSize, 0)
      tr.setSelection(TextSelection.near(tr.doc.resolve(Math.min(target, tr.doc.content.size)), cursor === 'inside' ? 1 : 1))
      dispatch(tr.scrollIntoView())
    }
    return true
  }
}

export function insertPanel(kind: PanelKind): Command {
  return (state, dispatch, view) => {
    const type = node(state.schema, 'panel')
    const inner = paragraph(state.schema)
    if (!type || !inner) return false
    return insertTop([type.create({ kind }, inner)], 'inside')(state, dispatch, view)
  }
}

export function insertExpand(): Command {
  return (state, dispatch, view) => {
    const expand = node(state.schema, 'expand')
    const title = node(state.schema, 'expandTitle')
    const inner = paragraph(state.schema)
    if (!expand || !title || !inner) return false
    return insertTop([expand.create({ open: true }, [title.create(), inner])], 'inside')(state, dispatch, view)
  }
}

export function insertCodeBlock(): Command {
  return (state, dispatch, view) => {
    const type = node(state.schema, 'codeBlock')
    if (!type) return false
    return insertTop([type.create()], 'inside')(state, dispatch, view)
  }
}

export function insertDue(date: string): Command {
  return (state, dispatch, view) => {
    const type = node(state.schema, 'due')
    if (!type) return false
    const { from, to } = state.selection
    return replaceRange(from, to, type.create({ date }))(state, dispatch, view)
  }
}

export function insertEmbed(name: 'fileEmbed' | 'issueEmbed', attrs: Record<string, string | boolean>): Command {
  return (state, dispatch, view) => {
    const type = node(state.schema, name)
    if (!type) return false
    return insertTop([type.create(attrs)], 'after')(state, dispatch, view)
  }
}

export function setCodeLanguage(language: string): Command {
  return (state, dispatch) => {
    const { $from } = state.selection
    if ($from.parent.type.name !== 'codeBlock') return false
    if (dispatch) dispatch(state.tr.setNodeMarkup($from.before(), undefined, { ...$from.parent.attrs, language }).setMeta('addToHistory', false))
    return true
  }
}

export function insertAtom(name: 'toc' | 'childList'): Command {
  return (state, dispatch, view) => {
    const type = node(state.schema, name)
    if (!type) return false
    return insertTop([type.create()], 'after')(state, dispatch, view)
  }
}

function replaceRange(from: number, to: number, content: PmNode): Command {
  return (state, dispatch) => {
    if (dispatch) dispatch(state.tr.replaceWith(from, to, content).insert(from + content.nodeSize, state.schema.text(' ')).scrollIntoView())
    return true
  }
}

export function insertStatus(text: string, color: StatusColor, range: { from: number; to: number } | null): Command {
  return (state, dispatch, view) => {
    const type = node(state.schema, 'status')
    if (!type) return false
    const status = type.create({ text, color })
    const { from, to } = range ?? state.selection
    return replaceRange(from, to, status)(state, dispatch, view)
  }
}

export function insertMention(userId: number, label: string, range: { from: number; to: number }): Command {
  return (state, dispatch, view) => {
    const type = node(state.schema, 'mention')
    if (!type) return false
    return replaceRange(range.from, range.to, type.create({ userId, label }))(state, dispatch, view)
  }
}

export function insertLinkParagraph(href: string, label: string): Command {
  return (state, dispatch) => {
    const link = state.schema.marks.link
    const type = node(state.schema, 'paragraph')
    if (!link || !type || !label || !/^\/files\/[1-9]\d*\/edit\/design$/.test(href)) return false
    const next = type.create(null, state.schema.text(label, [link.create({ href })]))
    if (dispatch) {
      const { $to } = state.selection
      const at = $to.depth > 0 ? $to.after(1) : $to.pos
      const tr = state.tr.insert(at, next)
      dispatch(tr.setSelection(TextSelection.create(tr.doc, at + next.nodeSize - 1)).scrollIntoView())
    }
    return true
  }
}

export function insertPageLink(href: string, title: string, range: { from: number; to: number }): Command {
  return (state, dispatch) => {
    const link = state.schema.marks.link
    if (!link) return false
    if (dispatch) dispatch(state.tr.replaceWith(range.from, range.to, state.schema.text(title, [link.create({ href })])).insertText(' ', range.from + title.length).scrollIntoView())
    return true
  }
}

export function removeRange(from: number, to: number): Command {
  return (state, dispatch) => {
    if (dispatch) dispatch(state.tr.delete(from, to))
    return true
  }
}

export function toggleCodeBlock(): Command {
  return (state, dispatch) => {
    const type = node(state.schema, 'codeBlock')
    const { $from, $to } = state.selection
    if (!type || !$from.sameParent($to) || !$from.parent.isTextblock) return false
    const plain = $from.parent.type === type
    const target = plain ? node(state.schema, 'paragraph') : type
    if (!target) return false
    if (dispatch) dispatch(state.tr.setBlockType($from.before(), $to.after(), target).scrollIntoView())
    return true
  }
}

export function typeText(text: string): Command {
  return (state, dispatch) => {
    if (dispatch) dispatch(state.tr.insertText(text))
    return true
  }
}
