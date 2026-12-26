import { Fragment, type Attrs, type Node as PmNode, type Schema } from 'prosemirror-model'
import { TextSelection, type Command } from 'prosemirror-state'
import type { PanelKind, StatusColor } from './context'

type Range = { from: number; to: number }

function paragraph(schema: Schema): PmNode | null {
  return schema.nodes.paragraph?.create() ?? null
}

function insertTop(block: PmNode, cursor: 'inside' | 'after'): Command {
  return (state, dispatch) => {
    if (dispatch) {
      const { $from } = state.selection
      const emptyHere = $from.depth === 1 && $from.parent.isTextblock && $from.parent.content.size === 0
      const at = emptyHere ? $from.before(1) : $from.after(Math.min(1, $from.depth))
      const tail = state.doc.childCount === 0 || (emptyHere ? $from.index(0) === state.doc.childCount - 1 : $from.indexAfter(0) === state.doc.childCount) ? paragraph(state.schema) : null
      const content = Fragment.from(tail ? [block, tail] : [block])
      const tr = emptyHere ? state.tr.replaceWith(at, $from.after(1), content) : state.tr.insert(at, content)
      const target = cursor === 'inside' ? at + 1 : at + block.nodeSize
      tr.setSelection(TextSelection.near(tr.doc.resolve(Math.min(target, tr.doc.content.size))))
      dispatch(tr.scrollIntoView())
    }
    return true
  }
}

function insertBlock(name: string, cursor: 'inside' | 'after', attrs: Attrs = {}, content: (schema: Schema) => (PmNode | null)[] = () => []): Command {
  return (state, dispatch, view) => {
    const type = state.schema.nodes[name]
    const inner = content(state.schema)
    const known = inner.filter((part) => part !== null)
    return type !== undefined && known.length === inner.length && insertTop(type.create(attrs, known), cursor)(state, dispatch, view)
  }
}

export const insertPanel = (kind: PanelKind) => insertBlock('panel', 'inside', { kind }, (schema) => [paragraph(schema)])

export const insertExpand = () => insertBlock('expand', 'inside', { open: true }, (schema) => [schema.nodes.expandTitle?.create() ?? null, paragraph(schema)])

export const insertCodeBlock = () => insertBlock('codeBlock', 'inside')

export const insertEmbed = (name: 'fileEmbed' | 'issueEmbed', attrs: Record<string, string | boolean>) => insertBlock(name, 'after', attrs)

export const insertAppBlock = (key: string) => insertBlock('appBlock', 'after', { key })

export const insertToc = () => insertBlock('toc', 'after')

function insertInline(name: string, attrs: Attrs, range?: Range): Command {
  return (state, dispatch) => {
    const type = state.schema.nodes[name]
    if (!type) return false
    const { from, to } = range ?? state.selection
    const inline = type.create(attrs)
    if (dispatch) dispatch(state.tr.replaceWith(from, to, inline).insert(from + inline.nodeSize, state.schema.text(' ')).scrollIntoView())
    return true
  }
}

export const insertDue = (date: string) => insertInline('due', { date })

export const insertStatus = (text: string, color: StatusColor) => insertInline('status', { text, color })

export const insertMention = (userId: number, label: string, range: Range) => insertInline('mention', { userId, label }, range)

export function insertPageLink(href: string, title: string, range: Range): Command {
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
