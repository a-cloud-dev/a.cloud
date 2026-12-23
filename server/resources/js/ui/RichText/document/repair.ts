import type { DocNode } from '../model/wire'
import { href, isImageReference } from './checks'
import { MARK_FIELDS, NODE_FIELDS } from './schema'

type Attrs = NonNullable<DocNode['attrs']>
type Mark = NonNullable<DocNode['marks']>[number]

function sound(attrs: Attrs, type: string, table: typeof NODE_FIELDS): Attrs {
  const fields = Object.hasOwn(table, type) ? table[type] : undefined
  return Object.fromEntries(Object.entries(attrs).filter(([name, value]) => fields !== undefined && Object.hasOwn(fields, name) && fields[name]?.(value) === true))
}

const isSoundMark = (mark: Mark): boolean => mark.type !== 'link' || href(mark.attrs?.['href'])

const isSoundNode = (node: DocNode): boolean => node.type !== 'image' || isImageReference(node.attrs?.['src'])

export function repairDocument(node: DocNode): DocNode {
  const { attrs, marks, content, ...rest } = node
  return {
    ...rest,
    ...(attrs ? { attrs: sound(attrs, node.type, NODE_FIELDS) } : {}),
    ...(marks ? { marks: marks.filter(isSoundMark).map((mark) => (mark.attrs ? { ...mark, attrs: sound(mark.attrs, mark.type, MARK_FIELDS) } : mark)) } : {}),
    ...(content ? { content: content.filter(isSoundNode).map(repairDocument) } : {}),
  }
}
