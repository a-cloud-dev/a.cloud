import { DOMSerializer, type Node as PmNode, type Schema } from 'prosemirror-model'
import { Plugin, PluginKey } from 'prosemirror-state'
import { Decoration, DecorationSet, type NodeView } from 'prosemirror-view'
import { createPart } from '../../hooks/createPart'
import { followLink } from '../../hooks/followLink'
import { validateDocument } from '../document/validate'
import { readNode } from '../model/load'
import type { DocNode } from '../model/wire'
import styles from '../richtext.module.css'

export type AppBlockLink = { title: string; href: string; note?: string }
export type AppBlock = { key: string; label: string; title?: string; links?: readonly AppBlockLink[]; doc?: DocNode | null; empty?: string; offered?: boolean }

function part(tag: string, className: string | undefined, text?: string): HTMLElement {
  const element = createPart(tag)
  if (className) element.className = className
  if (text !== undefined) element.textContent = text
  return element
}

function linkRow({ title, href, note }: AppBlockLink): HTMLElement {
  const anchor = part('a', styles.childItem, title)
  anchor.setAttribute('href', href)
  anchor.addEventListener('click', (event) => {
    if (event.metaKey || event.ctrlKey) return
    event.preventDefault()
    followLink(href)
  })
  const row = part('div', undefined)
  row.append(anchor, ...(note ? [part('span', styles.blockNote, note)] : []))
  return row
}

function included(schema: Schema, value: DocNode): globalThis.Node | null {
  const verdict = validateDocument(value)
  if (!verdict.ok) return null
  try {
    return DOMSerializer.fromSchema(schema).serializeFragment(readNode(schema, verdict.doc, []).content)
  } catch {
    return null
  }
}

function drawn(schema: Schema, block: AppBlock | undefined, key: string): HTMLElement[] {
  if (!block) return [part('div', styles.blockEmpty, key)]
  const text = block.doc ? included(schema, block.doc) : null
  const body = part('div', undefined)
  if (text) body.append(text)
  const rows = (block.links ?? []).map(linkRow)
  const nothing = !text && rows.length === 0 && block.empty ? [part('div', styles.blockEmpty, block.empty)] : []
  return [part('div', styles.tocTitle, block.title ?? block.label), ...(text ? [body] : []), ...rows, ...nothing]
}

const signOf = (decorations: readonly Decoration[]): string => decorations.map((decoration) => String(decoration.spec.sign ?? '')).join('')

function view(blocks: () => readonly AppBlock[]) {
  return (node: PmNode, _view: unknown, _position: unknown, decorations: readonly Decoration[]): NodeView => {
    const key = String(node.attrs.key)
    const dom = part('div', styles.childList)
    dom.setAttribute('contenteditable', 'false')
    dom.setAttribute('data-app-block', key)
    dom.append(...drawn(node.type.schema, blocks().find((block) => block.key === key), key))
    const sign = signOf(decorations)
    return {
      dom,
      update: (next, latest) => next.type === node.type && next.attrs.key === node.attrs.key && signOf(latest) === sign,
      ignoreMutation: () => true,
      stopEvent: (event) => event.target instanceof HTMLAnchorElement,
    }
  }
}

export function appBlocks(blocks: () => readonly AppBlock[]): Plugin {
  return new Plugin({
    key: new PluginKey('richAppBlocks'),
    props: {
      nodeViews: { appBlock: view(blocks) },
      decorations: (state) => {
        const found: Decoration[] = []
        state.doc.descendants((node, pos) => {
          if (node.type.name === 'appBlock') found.push(Decoration.node(pos, pos + node.nodeSize, {}, { sign: JSON.stringify(blocks().find((block) => block.key === node.attrs.key) ?? null) }))
          return !node.isTextblock
        })
        return DecorationSet.create(state.doc, found)
      },
    },
  })
}
