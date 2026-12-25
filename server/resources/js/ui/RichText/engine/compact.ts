import { richNodes } from '../blocks/nodes'
import { followLink } from '../../dom/followLink'
import { linkNavigation } from '../plugins/links'
import { appBlocks, type AppBlock } from '../plugins/appBlocks'
import { imageSources, type RichTextImage } from '../document/images'
import type { DocDefaults, DocNode, DocumentModel } from '../model/wire'
import { DEFAULT_PAGE, loadDocument } from '../model/load'
import { triggerPlugin, type TriggerStore } from '../plugins/trigger'
import type { MediaUrl } from '../schema/nodes'
import { TextEngine } from './TextEngine'

const COMPACT_DEFAULTS: DocDefaults = { fontFamily: 'Roboto', fontSize: 10.5, paragraph: { spacing: { before: 0, after: 4, line: 1.45, lineRule: 'auto' } } }

type CompactOptions = {
  readOnly: boolean
  label: string
  lang: string
  onChange: () => void
  media?: MediaUrl
  titles?: { toc: string; plainCode: string }
  images?: () => readonly RichTextImage[]
  blocks?: () => readonly AppBlock[]
  triggers?: TriggerStore
}

const NO_TITLES = { toc: '', plainCode: '' }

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
  const { readOnly, lang, titles = NO_TITLES, images, blocks = () => [], triggers } = options
  const nodes = richNodes({ lang, readOnly, tocTitle: titles.toc, childrenTitle: '', plainCode: titles.plainCode, children: () => [] })
  const loaded = loadDocument(compactModel(doc), options.media ?? ((src) => src), nodes)
  if (!loaded.ok) return createCompactEngine(null, options)
  return new TextEngine({ loaded: loaded.loaded, readOnly, label: options.label, lang, compact: true, onChange: options.onChange, plugins: [...(triggers ? [triggerPlugin(triggers)] : []), ...(readOnly ? [linkNavigation(followLink)] : []), ...(images ? [imageSources(images)] : []), appBlocks(blocks)] })
}
