import type { DocDefaults, DocNode, DocumentModel } from '../model/wire'
import { DEFAULT_PAGE, loadDocument } from '../model/load'
import { TextEngine } from './TextEngine'

const COMPACT_DEFAULTS: DocDefaults = { fontFamily: 'Roboto', fontSize: 10.5, paragraph: { spacing: { before: 0, after: 4, line: 1.45, lineRule: 'auto' } } }

type CompactOptions = { readOnly: boolean; label: string; lang: string; onChange: () => void }

export function compactModel(doc: DocNode | null): DocumentModel {
  return {
    kind: 'document',
    doc: doc && doc.type === 'doc' && doc.content?.length ? doc : { type: 'doc', content: [{ type: 'paragraph' }] },
    styles: [],
    defaults: COMPACT_DEFAULTS,
    page: DEFAULT_PAGE,
    headers: [],
    comments: [],
    media: [],
  }
}

export function createCompactEngine(doc: DocNode | null, options: CompactOptions): TextEngine {
  const loaded = loadDocument(compactModel(doc), (src) => src)
  if (!loaded.ok) return createCompactEngine(null, options)
  return new TextEngine({ loaded: loaded.loaded, readOnly: options.readOnly, label: options.label, lang: options.lang, compact: true, onChange: options.onChange })
}
