import { STATUS_COLORS } from '../blocks/context'
import { MAX_LIST_ITEMS, MAX_SPAN } from './limits'
import { color, flag, href, identifier, isImageReference, listOf, matching, none, number, oneOf, optional, shape, text, whole, type Check } from './checks'

type Fields = Readonly<Record<string, Check>>

const id = identifier
const embedHref: Check = (value) => value === '' || href(value)
const measures = (...names: readonly string[]): Fields => Object.fromEntries(names.map((name) => [name, optional(number)]))

const list = shape({ numId: optional(whole(0, Number.MAX_SAFE_INTEGER)), level: whole(0, 8), kind: oneOf('bullet', 'ordered'), format: matching(/^\w{1,40}$/), text: matching(/^.{0,40}$/u) })
const spacing = shape({ ...measures('before', 'after', 'line'), lineRule: optional(oneOf('auto', 'exact', 'atLeast')) })

const block: Fields = {
  id,
  styleId: identifier,
  align: optional(oneOf('left', 'center', 'right', 'justify')),
  indent: optional(shape(measures('left', 'right', 'firstLine', 'hanging'))),
  spacing: optional(spacing),
  list: optional(list),
}

export const NODE_FIELDS: Readonly<Record<string, Fields>> = {
  doc: {},
  text: {},
  paragraph: block,
  heading: { ...block, level: whole(1, 6) },
  hardBreak: {},
  pageBreak: { id },
  table: { id, widths: optional(listOf(number, MAX_SPAN)), styleId: identifier, borders: optional(none) },
  tableRow: { id, header: flag, height: optional(number) },
  tableCell: { id, colspan: whole(1, MAX_SPAN), rowspan: whole(1, MAX_SPAN), background: optional(color), vAlign: optional(oneOf('top', 'center', 'bottom')), borders: optional(none) },
  image: { id, src: isImageReference, alt: optional(text), width: number, height: number, wrap: oneOf('inline', 'left', 'right', 'break'), margin: optional(none) },
  panel: { id, kind: oneOf('info', 'note', 'warning', 'success') },
  expand: { id, open: flag },
  expandTitle: {},
  codeBlock: { id, language: matching(/^[\w+#. -]{0,40}$/) },
  toc: { id, items: listOf(shape({ id: text, text, level: whole(1, 6) }), MAX_LIST_ITEMS) },
  appBlock: { id, key: matching(/^[\w:.-]{1,80}$/) },
  status: { text, color: oneOf(...STATUS_COLORS) },
  mention: { userId: whole(0, Number.MAX_SAFE_INTEGER), label: text },
  due: { date: matching(/^(\d{4}-\d{2}-\d{2})?$/) },
  fileEmbed: { id, name: text, mime: text, href: embedHref },
  issueEmbed: { id, key: text, title: text, resolved: flag, href: embedHref },
}

export const MARK_FIELDS: Readonly<Record<string, Fields>> = {
  bold: {},
  italic: {},
  underline: { style: optional(none) },
  strike: {},
  superscript: {},
  subscript: {},
  textStyle: { color: optional(color), fontFamily: optional(matching(/^[^\p{Cc}\\'"<>{};]{0,100}$/u)), fontSize: optional(number) },
  highlight: { color },
  link: { href, title: optional(text) },
}
