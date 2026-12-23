import type { DOMOutputSpec, NodeSpec } from 'prosemirror-model'
import styles from '../surface.module.css'
import { bordersCss } from './borders'
import { asAlign, asIndent, asList, asSpacing } from './attrGuards'
import { css, drawnColor, drawnNumber } from './drawn'
import { imageWrapCss } from './imageWrap'
import { parsedImage, parsedParagraph } from './parseParagraph'
import { paragraphCss, styleClass, type ParagraphAttrsValue } from './paragraphStyle'

const VERTICAL: Readonly<Record<string, string>> = Object.assign(Object.create(null), { top: 'top', center: 'middle', bottom: 'bottom' })

const paragraphAttrs = {
  id: { default: null },
  styleId: { default: null },
  align: { default: null },
  indent: { default: null },
  spacing: { default: null },
  list: { default: null },
}

function readParagraph(attrs: Record<string, unknown>): ParagraphAttrsValue {
  return {
    id: typeof attrs.id === 'string' ? attrs.id : null,
    styleId: typeof attrs.styleId === 'string' ? attrs.styleId : null,
    align: asAlign(attrs.align),
    indent: asIndent(attrs.indent),
    spacing: asSpacing(attrs.spacing),
    list: asList(attrs.list),
  }
}

function paragraphDom(tag: string, attrs: Record<string, unknown>, level: number | null): DOMOutputSpec {
  const value = readParagraph(attrs)
  const dom: Record<string, string> = { class: styleClass(value.styleId, level), style: paragraphCss(value) }
  if (value.id) dom['data-id'] = value.id
  return [tag, dom, 0]
}

export type MediaUrl = (src: string) => string

export function buildNodes(media: MediaUrl): Record<string, NodeSpec> {
  return {
    doc: { content: 'block+', attrs: { comments: { default: [] } } },
    paragraph: {
      group: 'block',
      content: 'inline*',
      attrs: paragraphAttrs,
      defining: true,
      parseDOM: [{ tag: 'p', getAttrs: (dom) => parsedParagraph(dom) }],
      toDOM: (node) => paragraphDom('p', node.attrs, null),
    },
    heading: {
      group: 'block',
      content: 'inline*',
      attrs: { ...paragraphAttrs, level: { default: 1 } },
      defining: true,
      parseDOM: [1, 2, 3, 4, 5, 6].map((level) => ({ tag: `h${level}`, getAttrs: (dom: HTMLElement) => ({ ...parsedParagraph(dom), level }) })),
      toDOM: (node) => {
        const level = Math.min(6, Math.max(1, Number(node.attrs.level) || 1))
        return paragraphDom(`h${level}`, node.attrs, level)
      },
    },
    pageBreak: {
      group: 'block',
      atom: true,
      selectable: true,
      attrs: { id: { default: null } },
      parseDOM: [{ tag: 'div[data-page-break]' }],
      toDOM: () => ['div', { class: styles.pageBreak, 'data-page-break': 'true', contenteditable: 'false' }],
    },
    opaqueBlock: {
      group: 'block',
      atom: true,
      selectable: true,
      attrs: { id: { default: null }, label: { default: '' }, ref: { default: '' }, text: { default: null } },
      toDOM: (node) => ['div', { class: styles.opaque, contenteditable: 'false', 'data-ref': String(node.attrs.ref) }, String(node.attrs.text ?? node.attrs.label)],
    },
    table: {
      group: 'block',
      content: 'tableRow+',
      tableRole: 'table',
      isolating: true,
      attrs: { id: { default: null }, widths: { default: null }, styleId: { default: null }, borders: { default: null } },
      parseDOM: [{ tag: 'table' }],
      toDOM: (node) => {
        const widths = Array.isArray(node.attrs.widths) ? node.attrs.widths.filter((value): value is number => (drawnNumber(value) ?? 0) > 0) : []
        const edges = bordersCss(node.attrs.borders).join(';')
        if (widths.length === 0) return ['table', { style: `width:100%;${edges}` }, ['tbody', 0]]
        const total = widths.reduce((sum, value) => sum + value, 0)
        return ['table', { style: `width:${total}pt;${edges}` }, ['colgroup', ...widths.map((value): DOMOutputSpec => ['col', { style: `width:${value}pt` }])], ['tbody', 0]]
      },
    },
    tableRow: {
      content: 'tableCell*',
      tableRole: 'row',
      attrs: { id: { default: null }, header: { default: false }, height: { default: null } },
      parseDOM: [{ tag: 'tr' }],
      toDOM: (node) => {
        const height = css('height', drawnNumber(node.attrs.height), 'pt')
        return ['tr', height.length > 0 ? { style: height.join(';') } : {}, 0]
      },
    },
    tableCell: {
      content: 'block+',
      tableRole: 'cell',
      isolating: true,
      attrs: {
        id: { default: null },
        colspan: { default: 1 },
        rowspan: { default: 1 },
        colwidth: { default: null },
        background: { default: null },
        vAlign: { default: null },
        borders: { default: null },
      },
      parseDOM: [
        {
          tag: 'td',
          getAttrs: (dom) => ({
            colspan: Number(dom.getAttribute('colspan')) || 1,
            rowspan: Number(dom.getAttribute('rowspan')) || 1,
          }),
        },
        { tag: 'th', getAttrs: (dom) => ({ colspan: Number(dom.getAttribute('colspan')) || 1, rowspan: Number(dom.getAttribute('rowspan')) || 1 }) },
      ],
      toDOM: (node) => {
        const vAlign = VERTICAL[String(node.attrs.vAlign)] ?? null
        const style = [...css('background', drawnColor(node.attrs.background)), ...bordersCss(node.attrs.borders), ...css('vertical-align', vAlign)]
        const dom: Record<string, string | number> = {}
        for (const span of ['colspan', 'rowspan'] as const) {
          const value = drawnNumber(node.attrs[span])
          if (value !== null && value !== 1) dom[span] = value
        }
        if (style.length > 0) dom.style = style.join(';')
        return ['td', dom, 0]
      },
    },
    text: { group: 'inline' },
    hardBreak: { group: 'inline', inline: true, selectable: false, parseDOM: [{ tag: 'br' }], toDOM: () => ['br'] },
    tab: { group: 'inline', inline: true, atom: true, selectable: false, toDOM: () => ['span', { style: 'display:inline-block;width:36pt' }, '​'] },
    image: {
      group: 'inline',
      inline: true,
      draggable: true,
      attrs: { src: { default: '' }, alt: { default: null }, width: { default: 100 }, height: { default: 100 }, id: { default: null }, wrap: { default: 'inline' }, margin: { default: null } },
      parseDOM: ['img[data-image]', 'img[src]'].map((tag) => ({ tag, getAttrs: (dom: HTMLElement) => parsedImage(dom) })),
      toDOM: (node) => ['img', imageDom(media, node.attrs)],
    },
    field: {
      group: 'inline',
      inline: true,
      atom: true,
      selectable: true,
      attrs: { field: { default: 'PAGE' }, text: { default: '1' }, ref: { default: null } },
      toDOM: (node) => ['span', { class: styles.field, 'data-field': String(node.attrs.field), contenteditable: 'false' }, String(node.attrs.text ?? '1')],
    },
    commentAnchor: {
      group: 'inline',
      inline: true,
      atom: true,
      selectable: false,
      attrs: { commentId: { default: '' }, edge: { default: 'start' } },
      toDOM: (node) => ['span', { class: styles.silentMarker, 'data-comment-anchor': String(node.attrs.commentId), 'data-edge': String(node.attrs.edge), contenteditable: 'false' }],
    },
    opaqueInline: {
      group: 'inline',
      inline: true,
      atom: true,
      selectable: true,
      attrs: { label: { default: '' }, ref: { default: '' }, text: { default: null }, commentId: { default: null } },
      toDOM: (node) => opaqueInlineDom(String(node.attrs.label), String(node.attrs.ref), node.attrs.text),
    },
  }
}

function imageDom(media: MediaUrl, attrs: Record<string, unknown>): Record<string, string> {
  const src = String(attrs.src)
  const dom = {
    src: media(src),
    alt: String(attrs.alt ?? ''),
    style: [...css('width', drawnNumber(attrs.width), 'pt'), ...css('height', drawnNumber(attrs.height), 'pt'), imageWrapCss(attrs.wrap, attrs.margin)].join(';'),
    'data-width': String(attrs.width),
    'data-height': String(attrs.height),
    'data-wrap': String(attrs.wrap),
  }
  return src.startsWith('data:') ? dom : { ...dom, 'data-image': src }
}

const SILENT_MARKERS = new Set(['bookmarkStart', 'bookmarkEnd', 'commentRangeStart', 'commentRangeEnd', 'commentReference', 'proofErr'])

function opaqueInlineDom(label: string, ref: string, text: unknown): DOMOutputSpec {
  const attrs = { contenteditable: 'false', 'data-ref': ref }
  if (SILENT_MARKERS.has(label)) return ['span', { ...attrs, class: styles.silentMarker }]
  if (label === 'footnoteReference') return ['sup', { ...attrs, class: styles.noteMarker }, '*']
  if (label === 'AlternateContent') return ['span', { ...attrs, class: styles.opaqueInline, title: label }, '▣']
  return ['span', { ...attrs, class: styles.opaqueInline }, String(text ?? label)]
}
