import type { Plugin } from 'prosemirror-state'
import type { RichContext } from '../blocks/context'
import { richNodes } from '../blocks/nodes'
import { codeHighlight } from '../code/plugin'
import { loadDocument } from '../model/load'
import type { DocumentModel, JsonValue } from '../model/wire'
import { commentPlugin, headingPos, refreshToc, tocPlugin, type CommentAnchor } from '../plugins/anchors'
import { expandToggle, linkNavigation } from '../plugins/links'
import { TriggerStore, triggerPlugin } from '../plugins/trigger'
import type { MediaUrl } from '../schema/nodes'
import type { History } from './keymap'
import { TextEngine } from './TextEngine'

export type RichOptions = {
  model: JsonValue | DocumentModel
  label: string
  lang: string
  readOnly: boolean
  tickable?: boolean
  compact?: boolean
  context: Omit<RichContext, 'readOnly' | 'lang' | 'children'> & { children?: RichContext['children'] }
  media?: MediaUrl
  plugins?: Plugin[]
  history?: History
  onAnchor?: (id: number) => void
  onChange: () => void
  onNavigate: (href: string) => void
}

export type RichEngine = { engine: TextEngine; triggers: TriggerStore; hasChildren: boolean; snapshot: () => JsonValue; setAnchors: (anchors: readonly CommentAnchor[]) => void }

const sameUrl: MediaUrl = (src) => src

export function createRichEngine(options: RichOptions): RichEngine | null {
  const { lang, readOnly, context, onAnchor, plugins = [] } = options
  const nodes = richNodes({ ...context, children: context.children ?? (() => []), lang, readOnly })
  const loaded = loadDocument(JSON.parse(JSON.stringify(options.model)), options.media ?? sameUrl, nodes)
  if (!loaded.ok) return null
  const triggers = new TriggerStore()
  const anchors: { list: readonly CommentAnchor[] } = { list: [] }
  let ready = false
  const holder: { engine: TextEngine | null } = { engine: null }
  const view = () => holder.engine?.getView() ?? null
  const scroll = (ordinal: number) => {
    const shown = view()
    const pos = shown ? headingPos(shown.state.doc, ordinal) : null
    const dom = shown && pos !== null ? shown.nodeDOM(pos) : null
    if (dom instanceof HTMLElement) dom.scrollIntoView({ behavior: 'smooth', block: 'start' })
  }
  const engine = new TextEngine({
    loaded: loaded.loaded,
    readOnly,
    tickable: options.tickable,
    label: options.label,
    lang,
    compact: options.compact,
    history: options.history,
    onChange: () => {
      if (ready) options.onChange()
    },
    plugins: [
      ...plugins,
      triggerPlugin(triggers),
      tocPlugin(scroll),
      commentPlugin(
        () => anchors.list,
        (id) => onAnchor?.(id),
      ),
      linkNavigation(options.onNavigate),
      expandToggle(),
      codeHighlight(view),
    ],
  })
  holder.engine = engine
  engine.exec(refreshToc)
  ready = true
  const setAnchors = (list: readonly CommentAnchor[]) => {
    anchors.list = list
    engine.redraw()
  }
  const snapshot = (): JsonValue => JSON.parse(JSON.stringify(engine.model()))
  return { engine, triggers, hasChildren: context.children !== undefined, setAnchors, snapshot }
}
