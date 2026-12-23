import type { DOMOutputSpec, NodeSpec } from 'prosemirror-model'
import type { RichContext } from './context'
import { languagePicker } from '../code/picker'
import { extraNodes } from './nodesExtra'
import styles from '../richtext.module.css'

type Item = { id: string; text: string; level: number }

function readItems(value: unknown): Item[] {
  if (!Array.isArray(value)) return []
  return value.flatMap((entry): Item[] => {
    if (typeof entry !== 'object' || entry === null) return []
    if (!('id' in entry) || !('text' in entry) || !('level' in entry)) return []
    const { id, text, level } = entry
    return typeof id === 'string' && typeof text === 'string' && typeof level === 'number' ? [{ id, text, level }] : []
  })
}

function tocDom(title: string, items: readonly Item[]): DOMOutputSpec {
  const rows: DOMOutputSpec[] = items.map((item) => ['a', { class: `${styles.tocItem} ${styles[`tocLevel${Math.min(item.level, 3)}`] ?? ''}`, 'data-target': item.id, href: `#${item.id}` }, item.text])
  return ['div', { class: styles.toc, contenteditable: 'false' }, ['div', { class: styles.tocTitle }, title], ...rows]
}

export function richNodes(context: RichContext): Record<string, NodeSpec> {
  return {
    panel: {
      group: 'block',
      content: 'block+',
      defining: true,
      attrs: { id: { default: null }, kind: { default: 'info' } },
      parseDOM: [{ tag: 'div[data-panel]', getAttrs: (dom) => ({ kind: dom.getAttribute('data-panel') ?? 'info' }) }],
      toDOM: (node) => ['div', { class: `${styles.panel} ${styles[`panel_${String(node.attrs.kind)}`] ?? ''}`, 'data-panel': String(node.attrs.kind) }, 0],
    },
    expand: {
      group: 'block',
      content: 'expandTitle block+',
      defining: true,
      isolating: true,
      attrs: { id: { default: null }, open: { default: true } },
      parseDOM: [{ tag: 'div[data-open]', getAttrs: (dom) => ({ open: dom.getAttribute('data-open') !== 'false' }) }],
      toDOM: (node) => ['div', { class: styles.expand, 'data-open': String(node.attrs.open !== false) }, 0],
    },
    expandTitle: {
      content: 'inline*',
      defining: true,
      parseDOM: [{ tag: 'div[data-expand-title]' }],
      toDOM: () => ['div', { class: styles.expandTitle, 'data-expand-title': 'true' }, 0],
    },
    codeBlock: {
      group: 'block',
      content: 'text*',
      marks: '',
      code: true,
      defining: true,
      attrs: { id: { default: null }, language: { default: '' } },
      parseDOM: [{ tag: 'pre', preserveWhitespace: 'full' }],
      toDOM: (node) => ['pre', { class: styles.code, spellcheck: 'false' }, languagePicker(String(node.attrs.language ?? ''), context), ['code', 0]],
    },
    toc: {
      group: 'block',
      atom: true,
      selectable: true,
      attrs: { id: { default: null }, items: { default: [] } },
      toDOM: (node) => tocDom(context.tocTitle, readItems(node.attrs.items)),
    },
    appBlock: {
      group: 'block',
      atom: true,
      selectable: true,
      attrs: { id: { default: null }, key: { default: '' } },
      parseDOM: [{ tag: 'div[data-app-block]', getAttrs: (dom) => ({ key: dom.getAttribute('data-app-block') ?? '' }) }],
      toDOM: (node) => ['div', { class: styles.childList, contenteditable: 'false', 'data-app-block': String(node.attrs.key) }],
    },
    childList: {
      group: 'block',
      atom: true,
      selectable: true,
      attrs: { id: { default: null } },
      toDOM: () => {
        const rows: DOMOutputSpec[] = context.children().map((child) => ['a', { class: styles.childItem, href: child.href }, `${child.emoji ? `${child.emoji} ` : ''}${child.title || '…'}`])
        return ['div', { class: styles.childList, contenteditable: 'false' }, ['div', { class: styles.tocTitle }, context.childrenTitle], ...rows]
      },
    },
    status: {
      group: 'inline',
      inline: true,
      atom: true,
      selectable: true,
      attrs: { text: { default: '' }, color: { default: 'grey' } },
      parseDOM: [{ tag: 'span[data-status]', priority: 60, getAttrs: (dom) => ({ text: dom.getAttribute('data-text') ?? '', color: dom.getAttribute('data-color') ?? 'grey' }) }],
      toDOM: (node) => ['span', { class: `${styles.status} ${styles[`status_${String(node.attrs.color)}`] ?? ''}`, 'data-status': 'true', 'data-text': String(node.attrs.text), 'data-color': String(node.attrs.color) }, String(node.attrs.text).toUpperCase()],
    },
    mention: {
      group: 'inline',
      inline: true,
      atom: true,
      selectable: true,
      attrs: { userId: { default: 0 }, label: { default: '' } },
      parseDOM: [{ tag: 'span[data-user]', priority: 60, getAttrs: (dom) => ({ userId: Number(dom.getAttribute('data-user')), label: dom.textContent ?? '' }) }],
      toDOM: (node) => ['span', { class: styles.mention, 'data-user': String(node.attrs.userId) }, String(node.attrs.label)],
    },
    ...extraNodes(context),
  }
}

export { readItems }
