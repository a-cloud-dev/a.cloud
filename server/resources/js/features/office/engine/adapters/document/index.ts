import { createElement } from 'react'
import { Redo2Icon, SearchIcon, Undo2Icon } from 'lucide-react'
import type { EditorAdapter } from '@/ui/editor/adapter'
import { CommentsPanel } from './CommentsPanel'
import { ContentsPanel } from './ContentsPanel'
import { FindReplacePanel } from './FindReplacePanel'
import { ICONS } from './icons'
import { Ruler } from './Ruler'
import { checked } from './state'
import { StylesControls } from './StylesControls'
import { ViewControls } from './ViewControls'

export const documentAdapter: EditorAdapter = {
  kind: 'document',
  queries: { format: 'format.state', inspect: 'styles.inspect', section: 'layout.section', styles: 'styles.list' },
  tabs: ['Home', 'Insert', 'Layout', 'References', 'Review', 'View'],
  groupOrder: { Home: ['Font', 'Paragraph', 'Styles', 'Clipboard', 'Editing'] },
  quick: [
    { id: 'edit.undo', icon: Undo2Icon },
    { id: 'edit.redo', icon: Redo2Icon },
    { id: 'edit.findReplace', icon: SearchIcon },
  ],
  floating: ['format.bold', 'format.italic', 'format.underline', 'format.strikethrough', 'format.clear'],
  icons: ICONS,
  zoom: { min: 0.25, max: 3, steps: [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2, 3], initial: 1, phone: 0.5 },
  checked,
  parameterPanels: ['review.newComment'],
  panelCommands: { 'review.newComment': 'comments-compose', 'review.comments': 'comments', 'references.toc': 'contents', 'edit.findReplace': 'replace', 'edit.find': 'find', 'edit.advancedFind': 'find' },
  inputPanelShortcut: (event, apple) => {
    const mod = apple ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey
    return mod && event.altKey && !event.shiftKey && event.code === (apple ? 'KeyA' : 'KeyM') ? 'review.newComment' : undefined
  },
  context: ['format.bold', 'format.italic', 'format.underline', 'edit.findReplace', 'review.newComment'],
  Header: Ruler,
  tabExtras: { Home: StylesControls, View: ViewControls },
  extraWidth: 416,
  Panel: (props) => props.panel === 'contents' ? createElement(ContentsPanel, props) : props.panel.startsWith('comments') ? createElement(CommentsPanel, props) : createElement(FindReplacePanel, props),
}
