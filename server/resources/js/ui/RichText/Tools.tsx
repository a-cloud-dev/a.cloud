import { useSyncExternalStore } from 'react'
import { BoldIcon, ItalicIcon, ListChecksIcon, ListIcon, ListOrderedIcon, StrikethroughIcon, UnderlineIcon } from 'lucide-react'
import type { LucideIcon } from '../Icon'
import { ToolbarButton } from '../kit'
import { useT, type MessageKey } from '@/i18n'
import { toggleList, type ListKind } from './commands/lists'
import { toggle } from './commands/marks'
import type { TextEngine } from './engine/TextEngine'

type ToolProps = { icon: LucideIcon; label: string; shortcut?: string; pressed?: boolean; disabled?: boolean; onClick: () => void }

export function Tool(props: ToolProps) {
  return <ToolbarButton {...props} onMouseDown={(event) => event.preventDefault()} />
}

export const useToolbar = (engine: TextEngine) => useSyncExternalStore(engine.subscribe, engine.getToolbar, engine.getToolbar)

type Mark = 'bold' | 'italic' | 'underline' | 'strike'

const MARKS: Record<Mark, { icon: LucideIcon; label: MessageKey }> = {
  bold: { icon: BoldIcon, label: 'rt.bold' },
  italic: { icon: ItalicIcon, label: 'rt.italic' },
  underline: { icon: UnderlineIcon, label: 'rt.underline' },
  strike: { icon: StrikethroughIcon, label: 'rt.strike' },
}

export function MarkTool({ engine, mark, shortcut }: { engine: TextEngine; mark: Mark; shortcut?: string }) {
  const t = useT()
  const pressed = useToolbar(engine)[mark]
  return <Tool icon={MARKS[mark].icon} label={t(MARKS[mark].label)} shortcut={shortcut} pressed={pressed} onClick={() => void engine.exec(toggle(mark))} />
}

const LISTS: readonly { kind: ListKind; icon: LucideIcon; label: MessageKey }[] = [
  { kind: 'bullet', icon: ListIcon, label: 'rt.slash.bullets' },
  { kind: 'ordered', icon: ListOrderedIcon, label: 'rt.slash.numbers' },
  { kind: 'check', icon: ListChecksIcon, label: 'rt.slash.todo' },
]

export function ListTools({ engine }: { engine: TextEngine }) {
  const t = useT()
  const { list } = useToolbar(engine)
  return LISTS.map(({ kind, icon, label }) => <Tool key={kind} icon={icon} label={t(label)} pressed={list === kind} onClick={() => void engine.exec(toggleList(kind))} />)
}
