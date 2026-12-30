import type { MarkSpec } from 'prosemirror-model'
import styles from '../surface.module.css'
import { css, drawnColor, drawnFont, drawnNumber } from './drawn'
import { fontStack } from './fonts'
import { isActiveHref } from '@/href'
import { insideApps } from '../../dom/address'

function readStyle(dom: HTMLElement) {
  const { color, fontFamily, fontSize } = dom.style
  const px = /([\d.]+)px/.exec(fontSize)
  const points = /([\d.]+)pt/.exec(fontSize)
  const size = points ? Number(points[1]) : px ? Math.round(Number(px[1]) * 0.75 * 2) / 2 : null
  const family = fontFamily.split(',')[0]?.replaceAll(/["']/g, '').trim() ?? ''
  return { color: /^#[0-9a-f]{6}$/i.test(color) ? color : null, fontFamily: family || null, fontSize: size }
}

export const MARKS: Record<string, MarkSpec> = {
  bold: {
    parseDOM: [{ tag: 'strong' }, { tag: 'b', getAttrs: (dom) => (dom.style.fontWeight === 'normal' ? false : null) }, { style: 'font-weight=bold' }, { style: 'font-weight', getAttrs: (value) => (Number(value) >= 600 ? null : false) }],
    toDOM: () => ['strong', { style: 'font-weight:700' }, 0],
  },
  italic: { parseDOM: [{ tag: 'em' }, { tag: 'i', getAttrs: (dom) => (dom.style.fontStyle === 'normal' ? false : null) }, { style: 'font-style=italic' }], toDOM: () => ['em', 0] },
  underline: { attrs: { style: { default: null } }, parseDOM: [{ tag: 'u' }, { style: 'text-decoration', getAttrs: (value) => (value.includes('underline') ? {} : false) }], toDOM: () => ['u', 0] },
  strike: { parseDOM: [{ tag: 's' }, { tag: 'strike' }, { tag: 'del' }, { style: 'text-decoration', getAttrs: (value) => (value.includes('line-through') ? {} : false) }], toDOM: () => ['s', 0] },
  superscript: { excludes: 'subscript', parseDOM: [{ tag: 'sup' }, { style: 'vertical-align=super' }], toDOM: () => ['sup', 0] },
  subscript: { excludes: 'superscript', parseDOM: [{ tag: 'sub' }, { style: 'vertical-align=sub' }], toDOM: () => ['sub', 0] },
  textStyle: {
    attrs: { color: { default: null }, fontFamily: { default: null }, fontSize: { default: null } },
    parseDOM: [
      {
        tag: 'span',
        getAttrs: (dom) => {
          const read = readStyle(dom)
          return read.color || read.fontFamily || read.fontSize ? read : false
        },
      },
    ],
    toDOM: (mark) => {
      const family = drawnFont(mark.attrs.fontFamily)
      const style = [...css('color', drawnColor(mark.attrs.color)), ...css('font-family', family === null ? null : fontStack(family)), ...css('font-size', drawnNumber(mark.attrs.fontSize), 'pt')]
      return ['span', { style: style.join(';') }, 0]
    },
  },
  highlight: {
    attrs: { color: { default: '#ffff00' } },
    parseDOM: [{ tag: 'mark', getAttrs: (dom) => ({ color: /^#[0-9a-f]{6}$/i.test(dom.style.backgroundColor) ? dom.style.backgroundColor : '#ffff00' }) }],
    toDOM: (mark) => ['mark', { style: css('background', drawnColor(mark.attrs.color)).join(';') }, 0],
  },
  link: {
    attrs: { href: { default: '' }, title: { default: null } },
    inclusive: false,
    parseDOM: [{ tag: 'a[href]', getAttrs: (dom) => (isActiveHref(dom.getAttribute('href') ?? '') ? { href: dom.getAttribute('href'), title: dom.getAttribute('title') } : false) }],
    toDOM: (mark) => {
      const href = String(mark.attrs.href)
      if (!isActiveHref(href)) return ['span', { 'data-href': href }, 0]
      return ['a', { href, title: mark.attrs.title ?? undefined, rel: insideApps(href) === null ? 'noopener noreferrer nofollow' : 'noopener nofollow', target: '_blank' }, 0]
    },
  },
  comment: { attrs: { id: { default: '' } }, inclusive: false, toDOM: (mark) => ['span', { class: styles.commented, 'data-comment': String(mark.attrs.id) }, 0] },
  insertion: { attrs: { id: { default: '' }, author: { default: '' }, date: { default: '' } }, toDOM: () => ['ins', { class: styles.insertion }, 0] },
  deletion: { attrs: { id: { default: '' }, author: { default: '' }, date: { default: '' } }, toDOM: () => ['del', { class: styles.deletion }, 0] },
  opaqueMark: { attrs: { ref: { default: '' } }, toDOM: (mark) => ['span', { 'data-run-ref': String(mark.attrs.ref) }, 0] },
}
