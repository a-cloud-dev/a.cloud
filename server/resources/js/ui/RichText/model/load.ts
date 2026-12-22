import { Node as PmNode, type NodeSpec, type Schema } from 'prosemirror-model'
import { liftUnknown } from './kept'
import { createSchema } from '../schema'
import type { MediaUrl } from '../schema/nodes'
import { FALLBACK_DEFAULTS, StyleResolver, mergeStyles } from '../schema/styles'
import type { DocComment, DocDefaults, DocNode, DocStyle, DocumentModel, PageSetup } from './wire'

export type LoadedDocument = {
  schema: Schema
  doc: PmNode
  resolver: StyleResolver
  styles: DocStyle[]
  defaults: DocDefaults
  page: PageSetup
  rest: Omit<DocumentModel, 'doc' | 'styles' | 'defaults' | 'page'>
}

type LoadResult = { ok: true; loaded: LoadedDocument } | { ok: false; reason: string }

export const DEFAULT_PAGE: PageSetup = { width: 595.3, height: 841.9, margin: { top: 72, right: 72, bottom: 72, left: 72 }, landscape: false }

function sanePage(page: PageSetup | undefined): PageSetup {
  if (!page || !(page.width > 100) || !(page.height > 100)) return DEFAULT_PAGE
  return page
}

export function readNode(schema: Schema, node: DocNode, comments: readonly DocComment[]): PmNode {
  const doc = PmNode.fromJSON(schema, liftUnknown(schema, { ...node, attrs: { ...node.attrs, comments: JSON.parse(JSON.stringify(comments)) } }))
  doc.check()
  return doc
}

export function loadDocument(model: DocumentModel, media: MediaUrl, extensions: Record<string, NodeSpec> = {}): LoadResult {
  const styles = mergeStyles(model.styles)
  const defaults = model.defaults?.fontFamily ? model.defaults : FALLBACK_DEFAULTS
  const resolver = new StyleResolver(styles, defaults)
  const schema = createSchema(media, extensions)
  try {
    const doc = readNode(schema, model.doc, model.comments ?? [])
    const { doc: _doc, styles: _styles, defaults: _defaults, page, ...rest } = model
    return { ok: true, loaded: { schema, doc, resolver, styles, defaults, page: sanePage(page), rest } }
  } catch (error) {
    return { ok: false, reason: error instanceof Error ? error.message : 'invalid document' }
  }
}
