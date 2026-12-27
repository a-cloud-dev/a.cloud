import type { DocNode } from '../model/wire'

const textOf = (node: DocNode): string => (node.text ?? '') + (node.content ?? []).map(textOf).join('')

export const isBlank = (doc: DocNode): boolean => textOf(doc).trim() === ''
