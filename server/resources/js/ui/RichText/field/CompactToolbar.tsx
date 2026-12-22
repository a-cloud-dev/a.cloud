import { useSyncExternalStore } from 'react'
import { BoldIcon, HeadingIcon, ItalicIcon, LinkIcon, ListChecksIcon, ListIcon, ListOrderedIcon, Redo2Icon, RemoveFormattingIcon, StrikethroughIcon, UnderlineIcon, Undo2Icon } from 'lucide-react'
import { Icon, type LucideIcon } from '../../Icon'
import { ToolbarButton } from '../../kit'
import { clearFormatting } from '../commands/clear'
import { toggleList } from '../commands/lists'
import { toggle } from '../commands/marks'
import { HEADING_2, NORMAL, setStyle } from '../commands/styles'
import type { TextEngine } from '../engine/TextEngine'

export type CompactToolbarLabels = { toolbar: string; bold: string; italic: string; underline: string; strike: string; bullets: string; numbers: string; checks: string; heading: string; clear: string; undo: string; redo: string; link: string }

type Props = { engine: TextEngine; labels: CompactToolbarLabels; onLink: () => void }

type ToolProps = { icon: LucideIcon; label: string; pressed?: boolean; disabled?: boolean; onClick: () => void }

function Tool({ icon, label, pressed, disabled, onClick }: ToolProps) {
  return <ToolbarButton icon={<Icon icon={icon} size={20} />} label={label} pressed={pressed} disabled={disabled} onMouseDown={(event) => event.preventDefault()} onClick={onClick} />
}

export function CompactToolbar({ engine, labels, onLink }: Props) {
  const state = useSyncExternalStore(engine.subscribe, engine.getToolbar, engine.getToolbar)
  const heading = state.style.level !== null
  return (
    <div role="toolbar" aria-label={labels.toolbar} className="flex flex-wrap items-center gap-0.5 border-b border-border px-1 py-0.5">
      <Tool icon={Undo2Icon} label={labels.undo} disabled={!state.canUndo} onClick={() => void engine.undo()} />
      <Tool icon={Redo2Icon} label={labels.redo} disabled={!state.canRedo} onClick={() => void engine.redo()} />
      <Tool icon={HeadingIcon} label={labels.heading} pressed={heading} onClick={() => engine.exec(setStyle(heading ? NORMAL : HEADING_2, engine.resolver))} />
      <Tool icon={BoldIcon} label={labels.bold} pressed={state.bold} onClick={() => engine.exec(toggle('bold'))} />
      <Tool icon={ItalicIcon} label={labels.italic} pressed={state.italic} onClick={() => engine.exec(toggle('italic'))} />
      <Tool icon={UnderlineIcon} label={labels.underline} pressed={state.underline} onClick={() => engine.exec(toggle('underline'))} />
      <Tool icon={StrikethroughIcon} label={labels.strike} pressed={state.strike} onClick={() => engine.exec(toggle('strike'))} />
      <Tool icon={ListIcon} label={labels.bullets} pressed={state.list === 'bullet'} onClick={() => engine.exec(toggleList('bullet'))} />
      <Tool icon={ListOrderedIcon} label={labels.numbers} pressed={state.list === 'ordered'} onClick={() => engine.exec(toggleList('ordered'))} />
      <Tool icon={ListChecksIcon} label={labels.checks} pressed={state.list === 'check'} onClick={() => engine.exec(toggleList('check'))} />
      <Tool icon={LinkIcon} label={labels.link} pressed={state.link !== null} onClick={onLink} />
      <Tool icon={RemoveFormattingIcon} label={labels.clear} onClick={() => engine.exec(clearFormatting)} />
    </div>
  )
}
