import { useT } from '@/i18n'
import { useSyncExternalStore } from 'react'
import { BoldIcon, HeadingIcon, ItalicIcon, LinkIcon, ListChecksIcon, ListIcon, ListOrderedIcon, Redo2Icon, RemoveFormattingIcon, StrikethroughIcon, UnderlineIcon, Undo2Icon } from 'lucide-react'
import type { LucideIcon } from '../../Icon'
import { ToolbarButton } from '../../kit'
import { clearFormatting } from '../commands/clear'
import { toggleList } from '../commands/lists'
import { toggle } from '../commands/marks'
import { HEADING_2, NORMAL, setStyle } from '../commands/styles'
import type { TextEngine } from '../engine/TextEngine'

type Props = { engine: TextEngine; onLink: () => void }

type ToolProps = { icon: LucideIcon; label: string; pressed?: boolean; disabled?: boolean; onClick: () => void }

function Tool({ icon, label, pressed, disabled, onClick }: ToolProps) {
  return <ToolbarButton icon={icon} label={label} pressed={pressed} disabled={disabled} onMouseDown={(event) => event.preventDefault()} onClick={onClick} />
}

export function CompactToolbar({ engine, onLink }: Props) {
  const t = useT()
  const state = useSyncExternalStore(engine.subscribe, engine.getToolbar, engine.getToolbar)
  const heading = state.style.level !== null
  return (
    <div role="toolbar" aria-label={t('rt.toolbar')} className="flex flex-wrap items-center gap-0.5 border-b border-border px-1 py-0.5">
      <Tool icon={Undo2Icon} label={t('rt.undo')} disabled={!state.canUndo} onClick={() => void engine.undo()} />
      <Tool icon={Redo2Icon} label={t('rt.redo')} disabled={!state.canRedo} onClick={() => void engine.redo()} />
      <Tool icon={HeadingIcon} label={t('rt.slash.h2')} pressed={heading} onClick={() => engine.exec(setStyle(heading ? NORMAL : HEADING_2, engine.resolver))} />
      <Tool icon={BoldIcon} label={t('rt.bold')} pressed={state.bold} onClick={() => engine.exec(toggle('bold'))} />
      <Tool icon={ItalicIcon} label={t('rt.italic')} pressed={state.italic} onClick={() => engine.exec(toggle('italic'))} />
      <Tool icon={UnderlineIcon} label={t('rt.underline')} pressed={state.underline} onClick={() => engine.exec(toggle('underline'))} />
      <Tool icon={StrikethroughIcon} label={t('rt.strike')} pressed={state.strike} onClick={() => engine.exec(toggle('strike'))} />
      <Tool icon={ListIcon} label={t('rt.slash.bullets')} pressed={state.list === 'bullet'} onClick={() => engine.exec(toggleList('bullet'))} />
      <Tool icon={ListOrderedIcon} label={t('rt.slash.numbers')} pressed={state.list === 'ordered'} onClick={() => engine.exec(toggleList('ordered'))} />
      <Tool icon={ListChecksIcon} label={t('rt.slash.todo')} pressed={state.list === 'check'} onClick={() => engine.exec(toggleList('check'))} />
      <Tool icon={LinkIcon} label={t('rt.link')} pressed={state.link !== null} onClick={onLink} />
      <Tool icon={RemoveFormattingIcon} label={t('rt.clear')} onClick={() => engine.exec(clearFormatting)} />
    </div>
  )
}
