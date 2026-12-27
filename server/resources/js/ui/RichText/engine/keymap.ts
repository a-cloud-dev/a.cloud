import { baseKeymap, chainCommands, createParagraphNear, deleteSelection, joinBackward, liftEmptyBlock, selectNodeBackward, splitBlockAs } from 'prosemirror-commands'
import { keymap } from 'prosemirror-keymap'
import { undoInputRule } from 'prosemirror-inputrules'
import { Plugin, type Command } from 'prosemirror-state'
import { goToNextCell } from 'prosemirror-tables'
import { history, redo, undo } from 'prosemirror-history'
import { isPageKey } from '../../hotkeys'
import { changeListLevel } from '../commands/lists'
import { toggle } from '../commands/marks'
import { changeIndent, eachTextBlock } from '../commands/paragraph'
import { insertPageBreak } from '../commands/insert'
import { asList } from '../schema/attrGuards'

const splitAs = splitBlockAs((node, atEnd) => {
  if (node.type.name === 'heading' && atEnd) return { type: node.type.schema.nodes.paragraph ?? node.type, attrs: { id: null, styleId: null } }
  return { type: node.type, attrs: { ...node.attrs, id: null } }
})

const leaveEmptyListItem: Command = (state, dispatch) => {
  const { $from, empty } = state.selection
  const parent = $from.parent
  if (!empty || parent.content.size > 0 || !asList(parent.attrs.list)) return false
  if (dispatch) dispatch(state.tr.setNodeMarkup($from.before(), undefined, { ...parent.attrs, list: null, indent: null }))
  return true
}

const backspaceInListStart: Command = (state, dispatch) => {
  const { $from, empty } = state.selection
  if (!empty || $from.parentOffset > 0 || !asList($from.parent.attrs.list)) return false
  if (dispatch) dispatch(state.tr.setNodeMarkup($from.before(), undefined, { ...$from.parent.attrs, list: null, indent: null }))
  return true
}

const inList: Command = (state) => {
  let found = false
  eachTextBlock(state, (node) => {
    if (asList(node.attrs.list)) found = true
  })
  return found
}

const tabCommand: Command = chainCommands(goToNextCell(1), (state, dispatch, view) => (inList(state, undefined, view) ? changeListLevel(1)(state, dispatch, view) : changeIndent(1)(state, dispatch, view)))
const shiftTabCommand: Command = chainCommands(goToNextCell(-1), (state, dispatch, view) => (inList(state, undefined, view) ? changeListLevel(-1)(state, dispatch, view) : changeIndent(-1)(state, dispatch, view)))

const TABS = { Tab: tabCommand, 'Shift-Tab': shiftTabCommand }
const TABS_OF_FIELD = { Tab: chainCommands(goToNextCell(1), changeListLevel(1)), 'Shift-Tab': chainCommands(goToNextCell(-1), changeListLevel(-1)) }
const { Escape: _selectsBlock, ...FIELD_KEYS } = baseKeymap

const hardBreak: Command = (state, dispatch) => {
  const type = state.schema.nodes.hardBreak
  if (!type) return false
  if (dispatch) dispatch(state.tr.replaceSelectionWith(type.create()).scrollIntoView())
  return true
}

export const enterCommand: Command = chainCommands(leaveEmptyListItem, createParagraphNear, liftEmptyBlock, splitAs)

const leftToPage = (compact: boolean | undefined) =>
  new Plugin({
    props: {
      handleDOMEvents: {
        keydown: (view, event) =>
          event.key === 'Enter' && (event.metaKey || event.ctrlKey) && !view.state.selection.$from.parent.type.spec.code && (compact === true || isPageKey(event)),
      },
    },
  })

export type History = { plugins: Plugin[]; undo: Command; redo: Command }

export const ownHistory = (): History => ({ plugins: [history()], undo, redo })

export function editingKeymaps({ undo, redo }: History, compact?: boolean): Plugin[] {
  return [
    leftToPage(compact),
    keymap({
      Enter: enterCommand,
      'Shift-Enter': hardBreak,
      ...(compact ? {} : { 'Mod-Enter': insertPageBreak() }),
      'Mod-b': toggle('bold'),
      'Mod-i': toggle('italic'),
      'Mod-z': chainCommands(undoInputRule, undo),
      'Mod-y': redo,
      'Mod-Shift-z': redo,
      ...(compact ? TABS_OF_FIELD : TABS),
      Backspace: chainCommands(undoInputRule, backspaceInListStart, deleteSelection, joinBackward, selectNodeBackward),
    }),
    keymap(compact ? FIELD_KEYS : baseKeymap),
  ]
}
