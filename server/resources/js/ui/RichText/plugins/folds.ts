import type { Node as PmNode } from 'prosemirror-model'
import { Plugin, PluginKey } from 'prosemirror-state'
import { Decoration, DecorationSet, type EditorView } from 'prosemirror-view'

const TITLE = '[data-expand-title]'
const CLOSED = '[data-open="false"]'
const SHOW = 'foldshow'
const OWN_PRESS = 'a, button, input'

type Turned = ReadonlyMap<number, boolean>

const folds = new PluginKey<Turned>('richFolds')

type Fold = { node: PmNode; pos: number; at: number; open: boolean }

function foldsIn(doc: PmNode, turned: Turned): Fold[] {
  const found: Fold[] = []
  doc.descendants((node, pos) => {
    const at = found.length
    if (node.type.name === 'expand') found.push({ node, pos, at, open: turned.get(at) ?? node.attrs.open !== false })
    return !node.isTextblock
  })
  return found
}

const drawn = ({ node, pos, open }: Fold): Decoration[] => [
  Decoration.node(pos, pos + node.nodeSize, { 'data-open': String(open) }),
  Decoration.node(pos + 1, pos + 1 + (node.firstChild?.nodeSize ?? 0), { role: 'button', tabindex: '0', 'aria-expanded': String(open) }),
]

function turn(view: EditorView, title: Element): void {
  const pos = view.posAtDOM(title, 0) - 2
  const turned = folds.getState(view.state) ?? new Map<number, boolean>()
  const fold = foldsIn(view.state.doc, turned).find((one) => one.pos === pos)
  if (fold) view.dispatch(view.state.tr.setMeta(folds, new Map(turned).set(fold.at, !fold.open)))
}

function openAround(view: EditorView, inside: Element): void {
  const at = view.posAtDOM(inside, 0)
  const turned = folds.getState(view.state) ?? new Map<number, boolean>()
  const closed = foldsIn(view.state.doc, turned).filter((one) => !one.open && one.pos < at && at < one.pos + one.node.nodeSize)
  if (closed.length > 0) view.dispatch(view.state.tr.setMeta(folds, new Map([...turned, ...closed.map((one) => [one.at, true] as const)])))
}

function titleOf({ target }: Event): Element | null {
  if (!(target instanceof Element)) return null
  const title = target.closest(TITLE)
  return title && !title.contains(target.closest(OWN_PRESS)) ? title : null
}

function isMarked(title: Element): boolean {
  const marked = title.ownerDocument.getSelection()
  return marked !== null && !marked.isCollapsed && title.contains(marked.anchorNode)
}

export const isFolded = (element: Element): boolean => element.closest(CLOSED) !== null

export function showInFolds(element: Element): void {
  if (isFolded(element)) element.dispatchEvent(new Event(SHOW, { bubbles: true }))
}

export function readingFolds(isRead: () => boolean): Plugin<Turned> {
  return new Plugin<Turned>({
    key: folds,
    state: { init: () => new Map(), apply: (tr, turned) => tr.getMeta(folds) ?? turned },
    props: {
      decorations: (state) => (isRead() ? DecorationSet.create(state.doc, foldsIn(state.doc, folds.getState(state) ?? new Map()).flatMap(drawn)) : null),
      handleDOMEvents: {
        click: (view, event) => {
          const title = isRead() ? titleOf(event) : null
          if (!title || (isMarked(title) && event.detail !== 2)) return false
          turn(view, title)
          return true
        },
        [SHOW]: (view, { target }) => {
          if (!isRead() || !(target instanceof Element)) return false
          openAround(view, target)
          return true
        },
        keydown: (view, event) => {
          const title = isRead() ? titleOf(event) : null
          if (!title || title !== event.target || (event.key !== 'Enter' && event.key !== ' ')) return false
          event.preventDefault()
          if (!event.repeat) turn(view, title)
          return true
        },
      },
    },
  })
}
