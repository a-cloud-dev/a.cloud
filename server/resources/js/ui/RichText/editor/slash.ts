import { AtSignIcon, CalendarIcon, ChevronDownIcon, CircleCheckIcon, CodeIcon, FileUpIcon, HeadingIcon, InfoIcon, LinkIcon, ListChecksIcon, ListIcon, ListOrderedIcon, NetworkIcon, NotebookPenIcon, PaperclipIcon, SheetIcon, SquareKanbanIcon, TableOfContentsIcon, TagIcon, TriangleAlertIcon } from 'lucide-react'
import type { LucideIcon } from '../../Icon'
import { insertCodeBlock, insertExpand, insertPanel, insertToc, removeRange } from '../blocks/blocks'
import { insertTable } from '../commands/insert'
import { toggleList } from '../commands/lists'
import { HEADING_1, HEADING_2, HEADING_3, setStyle, type NamedStyle } from '../commands/styles'
import type { TextEngine } from '../engine/TextEngine'
import type { MessageKey } from '@/i18n'

type Action = 'status' | 'due' | 'children' | 'attach' | 'file' | 'issue' | 'page' | 'mention'

export type SlashActions = Readonly<Partial<Record<Action, () => void>>>

type SlashItem = {
  id: string
  label: MessageKey
  hint: MessageKey
  icon: LucideIcon
  group: MessageKey
  needs?: Action
  run?: (engine: TextEngine) => void
}

function heading(style: NamedStyle): (engine: TextEngine) => void {
  return (engine) => void engine.exec(setStyle(style, engine.resolver))
}

const SLASH_ITEMS: readonly SlashItem[] = [
  { id: 'h1', label: 'rt.slash.h1', hint: 'rt.slash.h1.hint', icon: HeadingIcon, group: 'rt.group.text', run: heading(HEADING_1) },
  { id: 'h2', label: 'rt.slash.h2', hint: 'rt.slash.h2.hint', icon: HeadingIcon, group: 'rt.group.text', run: heading(HEADING_2) },
  { id: 'h3', label: 'rt.slash.h3', hint: 'rt.slash.h3.hint', icon: HeadingIcon, group: 'rt.group.text', run: heading(HEADING_3) },
  { id: 'bullets', label: 'rt.slash.bullets', hint: 'rt.slash.bullets.hint', icon: ListIcon, group: 'rt.group.text', run: (engine) => void engine.exec(toggleList('bullet')) },
  { id: 'numbers', label: 'rt.slash.numbers', hint: 'rt.slash.numbers.hint', icon: ListOrderedIcon, group: 'rt.group.text', run: (engine) => void engine.exec(toggleList('ordered')) },
  { id: 'task', label: 'rt.slash.task', hint: 'rt.slash.task.hint', icon: ListChecksIcon, group: 'rt.group.text', needs: 'due', run: (engine) => void engine.exec(toggleList('check')) },
  { id: 'todo', label: 'rt.slash.todo', hint: 'rt.slash.todo.hint', icon: ListChecksIcon, group: 'rt.group.text', run: (engine) => void engine.exec(toggleList('check')) },
  { id: 'table', label: 'rt.slash.table', hint: 'rt.slash.table.hint', icon: SheetIcon, group: 'rt.group.blocks', run: (engine) => void engine.exec(insertTable(3, 3, 460)) },
  { id: 'code', label: 'rt.slash.code', hint: 'rt.slash.code.hint', icon: CodeIcon, group: 'rt.group.blocks', run: (engine) => void engine.exec(insertCodeBlock()) },
  { id: 'info', label: 'rt.slash.info', hint: 'rt.slash.info.hint', icon: InfoIcon, group: 'rt.group.panels', run: (engine) => void engine.exec(insertPanel('info')) },
  { id: 'note', label: 'rt.slash.note', hint: 'rt.slash.note.hint', icon: NotebookPenIcon, group: 'rt.group.panels', run: (engine) => void engine.exec(insertPanel('note')) },
  { id: 'warning', label: 'rt.slash.warning', hint: 'rt.slash.warning.hint', icon: TriangleAlertIcon, group: 'rt.group.panels', run: (engine) => void engine.exec(insertPanel('warning')) },
  { id: 'success', label: 'rt.slash.success', hint: 'rt.slash.success.hint', icon: CircleCheckIcon, group: 'rt.group.panels', run: (engine) => void engine.exec(insertPanel('success')) },
  { id: 'expand', label: 'rt.slash.expand', hint: 'rt.slash.expand.hint', icon: ChevronDownIcon, group: 'rt.group.panels', run: (engine) => void engine.exec(insertExpand()) },
  { id: 'toc', label: 'rt.slash.toc', hint: 'rt.slash.toc.hint', icon: TableOfContentsIcon, group: 'rt.group.macros', run: (engine) => void engine.exec(insertToc()) },
  { id: 'children', label: 'rt.slash.children', hint: 'rt.slash.children.hint', icon: NetworkIcon, group: 'rt.group.macros', needs: 'children' },
  { id: 'attach', label: 'rt.slash.attach', hint: 'rt.slash.attach.hint', icon: PaperclipIcon, group: 'rt.group.blocks', needs: 'attach' },
  { id: 'due', label: 'rt.slash.due', hint: 'rt.slash.due.hint', icon: CalendarIcon, group: 'rt.group.macros', needs: 'due' },
  { id: 'file', label: 'rt.slash.file', hint: 'rt.slash.file.hint', icon: FileUpIcon, group: 'rt.group.blocks', needs: 'file' },
  { id: 'issue', label: 'rt.slash.issue', hint: 'rt.slash.issue.hint', icon: SquareKanbanIcon, group: 'rt.group.blocks', needs: 'issue' },
  { id: 'status', label: 'rt.slash.status', hint: 'rt.slash.status.hint', icon: TagIcon, group: 'rt.group.macros', needs: 'status' },
  { id: 'page', label: 'rt.slash.page', hint: 'rt.slash.page.hint', icon: LinkIcon, group: 'rt.group.macros', needs: 'page' },
  { id: 'mention', label: 'rt.slash.mention', hint: 'rt.slash.mention.hint', icon: AtSignIcon, group: 'rt.group.macros', needs: 'mention' },
]

export function offered(actions: SlashActions): readonly SlashItem[] {
  return SLASH_ITEMS.filter((item) => item.needs === undefined || actions[item.needs] !== undefined)
}

export function matches(item: SlashItem, label: string, query: string): boolean {
  const needle = query.trim().toLowerCase()
  return needle.length === 0 || label.toLowerCase().includes(needle) || item.id.includes(needle)
}

export function runItem(engine: TextEngine, item: SlashItem, actions: SlashActions): void {
  item.run?.(engine)
  if (item.needs) actions[item.needs]?.()
}

export function runSlash(engine: TextEngine, item: SlashItem, range: { from: number; to: number }, actions: SlashActions): void {
  engine.exec(removeRange(range.from, range.to))
  runItem(engine, item, actions)
}
