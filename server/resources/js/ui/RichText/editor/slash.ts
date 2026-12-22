import { AtSignIcon, CalendarIcon, ChevronDownIcon, CircleCheckIcon, CodeIcon, FileUpIcon, HeadingIcon, InfoIcon, LinkIcon, ListChecksIcon, ListIcon, ListOrderedIcon, NetworkIcon, NotebookPenIcon, PaperclipIcon, SheetIcon, SquareKanbanIcon, TableOfContentsIcon, TagIcon, TriangleAlertIcon } from 'lucide-react'
import type { LucideIcon } from '../../Icon'
import { insertCodeBlock, insertExpand, insertPanel, insertToc, removeRange } from '../blocks/blocks'
import { insertTable } from '../commands/insert'
import { toggleList } from '../commands/lists'
import { HEADING_1, HEADING_2, HEADING_3, setStyle, type NamedStyle } from '../commands/styles'
import type { TextEngine } from '../engine/TextEngine'
import type { RichTextLabel } from '../labels'

type Action = 'status' | 'due' | 'children' | 'attach' | 'file' | 'issue' | 'page' | 'mention'

export type SlashActions = Readonly<Partial<Record<Action, () => void>>>

type SlashItem = {
  id: string
  label: RichTextLabel
  hint: RichTextLabel
  icon: LucideIcon
  group: RichTextLabel
  needs?: Action
  run?: (engine: TextEngine) => void
}

function heading(style: NamedStyle): (engine: TextEngine) => void {
  return (engine) => void engine.exec(setStyle(style, engine.resolver))
}

const SLASH_ITEMS: readonly SlashItem[] = [
  { id: 'h1', label: 'slash.h1', hint: 'slash.h1.hint', icon: HeadingIcon, group: 'group.text', run: heading(HEADING_1) },
  { id: 'h2', label: 'slash.h2', hint: 'slash.h2.hint', icon: HeadingIcon, group: 'group.text', run: heading(HEADING_2) },
  { id: 'h3', label: 'slash.h3', hint: 'slash.h3.hint', icon: HeadingIcon, group: 'group.text', run: heading(HEADING_3) },
  { id: 'bullets', label: 'slash.bullets', hint: 'slash.bullets.hint', icon: ListIcon, group: 'group.text', run: (engine) => void engine.exec(toggleList('bullet')) },
  { id: 'numbers', label: 'slash.numbers', hint: 'slash.numbers.hint', icon: ListOrderedIcon, group: 'group.text', run: (engine) => void engine.exec(toggleList('ordered')) },
  { id: 'task', label: 'slash.task', hint: 'slash.task.hint', icon: ListChecksIcon, group: 'group.text', needs: 'due', run: (engine) => void engine.exec(toggleList('check')) },
  { id: 'todo', label: 'slash.todo', hint: 'slash.todo.hint', icon: ListChecksIcon, group: 'group.text', run: (engine) => void engine.exec(toggleList('check')) },
  { id: 'table', label: 'slash.table', hint: 'slash.table.hint', icon: SheetIcon, group: 'group.blocks', run: (engine) => void engine.exec(insertTable(3, 3, 460)) },
  { id: 'code', label: 'slash.code', hint: 'slash.code.hint', icon: CodeIcon, group: 'group.blocks', run: (engine) => void engine.exec(insertCodeBlock()) },
  { id: 'info', label: 'slash.info', hint: 'slash.info.hint', icon: InfoIcon, group: 'group.panels', run: (engine) => void engine.exec(insertPanel('info')) },
  { id: 'note', label: 'slash.note', hint: 'slash.note.hint', icon: NotebookPenIcon, group: 'group.panels', run: (engine) => void engine.exec(insertPanel('note')) },
  { id: 'warning', label: 'slash.warning', hint: 'slash.warning.hint', icon: TriangleAlertIcon, group: 'group.panels', run: (engine) => void engine.exec(insertPanel('warning')) },
  { id: 'success', label: 'slash.success', hint: 'slash.success.hint', icon: CircleCheckIcon, group: 'group.panels', run: (engine) => void engine.exec(insertPanel('success')) },
  { id: 'expand', label: 'slash.expand', hint: 'slash.expand.hint', icon: ChevronDownIcon, group: 'group.panels', run: (engine) => void engine.exec(insertExpand()) },
  { id: 'toc', label: 'slash.toc', hint: 'slash.toc.hint', icon: TableOfContentsIcon, group: 'group.macros', run: (engine) => void engine.exec(insertToc()) },
  { id: 'children', label: 'slash.children', hint: 'slash.children.hint', icon: NetworkIcon, group: 'group.macros', needs: 'children' },
  { id: 'attach', label: 'slash.attach', hint: 'slash.attach.hint', icon: PaperclipIcon, group: 'group.blocks', needs: 'attach' },
  { id: 'due', label: 'slash.due', hint: 'slash.due.hint', icon: CalendarIcon, group: 'group.macros', needs: 'due' },
  { id: 'file', label: 'slash.file', hint: 'slash.file.hint', icon: FileUpIcon, group: 'group.blocks', needs: 'file' },
  { id: 'issue', label: 'slash.issue', hint: 'slash.issue.hint', icon: SquareKanbanIcon, group: 'group.blocks', needs: 'issue' },
  { id: 'status', label: 'slash.status', hint: 'slash.status.hint', icon: TagIcon, group: 'group.macros', needs: 'status' },
  { id: 'page', label: 'slash.page', hint: 'slash.page.hint', icon: LinkIcon, group: 'group.macros', needs: 'page' },
  { id: 'mention', label: 'slash.mention', hint: 'slash.mention.hint', icon: AtSignIcon, group: 'group.macros', needs: 'mention' },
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
