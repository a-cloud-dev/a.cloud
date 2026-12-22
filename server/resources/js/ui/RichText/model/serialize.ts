import type { Node as PmNode } from 'prosemirror-model'
import type { DocNode, DocStyle, DocumentModel, PageSetup, DocDefaults, JsonValue } from './wire'
import { restoreKept } from './kept'
import type { LoadedDocument } from './load'

type Json = { [key: string]: JsonValue }

const EDITOR_ONLY: ReadonlySet<string> = new Set(['colwidth', 'comments'])

function clean(node: Json): DocNode {
  const out: DocNode = { type: String(node.type) }
  const attrs = node.attrs
  if (attrs && typeof attrs === 'object' && !Array.isArray(attrs)) {
    const kept = Object.fromEntries(Object.entries(attrs).filter(([key]) => !EDITOR_ONLY.has(key)))
    if (Object.keys(kept).length > 0) out.attrs = kept
  }
  if (typeof node.text === 'string') out.text = node.text
  if (Array.isArray(node.marks)) out.marks = node.marks.filter((mark): mark is Json => typeof mark === 'object' && mark !== null && !Array.isArray(mark)).map((mark) => ({ type: String(mark.type), ...(mark.attrs && typeof mark.attrs === 'object' && !Array.isArray(mark.attrs) ? { attrs: mark.attrs } : {}) }))
  if (Array.isArray(node.content)) out.content = node.content.filter((child): child is Json => typeof child === 'object' && child !== null && !Array.isArray(child)).map(clean)
  return out
}

type DocumentParts = { styles: DocStyle[]; defaults: DocDefaults; page: PageSetup; rest: LoadedDocument['rest'] }

export function serializeDocument(doc: PmNode, parts: DocumentParts): DocumentModel {
  const root: Json = JSON.parse(JSON.stringify(doc.toJSON()))
  return { ...parts.rest, kind: 'document', doc: restoreKept(clean(root)), styles: parts.styles, defaults: parts.defaults, page: parts.page }
}

export function serializeNode(node: PmNode): DocNode {
  return restoreKept(clean(JSON.parse(JSON.stringify(node.toJSON()))))
}
