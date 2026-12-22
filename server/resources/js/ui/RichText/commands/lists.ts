import type { Command } from 'prosemirror-state'
import { asList } from '../schema/attrGuards'
import { updateBlocks, selectionBlocks } from './paragraph'
import type { ListAttrs } from '../model/wire'

export type ListKind = 'bullet' | 'ordered' | 'check'

const SPECS: Record<ListKind, Pick<ListAttrs, 'kind' | 'format' | 'text'>> = {
  bullet: { kind: 'bullet', format: 'bullet', text: '•' },
  ordered: { kind: 'ordered', format: 'decimal', text: '%1.' },
  check: { kind: 'bullet', format: 'bullet', text: '☐' },
}

export function listKindOf(list: ListAttrs | null): ListKind | null {
  if (!list) return null
  if (list.kind === 'ordered') return 'ordered'
  return list.text === '☐' || list.text === '☑' ? 'check' : 'bullet'
}

export function toggleList(kind: ListKind): Command {
  return (state, dispatch, view) => {
    const blocks = selectionBlocks(state)
    const allSame = blocks.length > 0 && blocks.every((node) => listKindOf(asList(node.attrs.list)) === kind)
    const spec = SPECS[kind]
    return updateBlocks((node) => {
      const current = asList(node.attrs.list)
      if (allSame) return { list: null, indent: null }
      return { list: { numId: null, level: current?.level ?? 0, ...spec } }
    })(state, dispatch, view)
  }
}

export function changeListLevel(direction: 1 | -1): Command {
  return updateBlocks((node) => {
    const list = asList(node.attrs.list)
    if (!list) return null
    const level = Math.min(8, Math.max(0, list.level + direction))
    if (level === list.level) return null
    return { list: { ...list, level, text: list.kind === 'ordered' ? levelText(level) : list.text }, indent: null }
  })
}

function levelText(level: number): string {
  return Array.from({ length: level + 1 }, (_, index) => `%${index + 1}`).join('.') + '.'
}

export function toggleCheckAt(pos: number): Command {
  return (state, dispatch) => {
    const node = state.doc.nodeAt(pos)
    const list = node ? asList(node.attrs.list) : null
    if (!node || !list || listKindOf(list) !== 'check') return false
    if (dispatch) dispatch(state.tr.setNodeMarkup(pos, undefined, { ...node.attrs, list: { ...list, text: list.text === '☐' ? '☑' : '☐' } }))
    return true
  }
}
