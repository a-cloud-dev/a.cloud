import { useT } from '@/i18n'
import { HeadingIcon, LinkIcon, Redo2Icon, RemoveFormattingIcon, Undo2Icon } from 'lucide-react'
import { clearFormatting } from '../commands/clear'
import { HEADING_2, NORMAL, setStyle } from '../commands/styles'
import type { TextEngine } from '../engine/TextEngine'
import { ListTools, MarkTool, Tool, useToolbar } from '../Tools'

type Props = { engine: TextEngine; onLink: () => void }

export function CompactToolbar({ engine, onLink }: Props) {
  const t = useT()
  const state = useToolbar(engine)
  const heading = state.style.level !== null
  return (
    <div role="toolbar" aria-label={t('rt.toolbar')} className="flex flex-wrap items-center gap-0.5 border-b border-border px-1 py-0.5">
      <Tool icon={Undo2Icon} label={t('rt.undo')} disabled={!state.canUndo} onClick={() => void engine.undo()} />
      <Tool icon={Redo2Icon} label={t('rt.redo')} disabled={!state.canRedo} onClick={() => void engine.redo()} />
      <Tool icon={HeadingIcon} label={t('rt.slash.h2')} pressed={heading} onClick={() => engine.exec(setStyle(heading ? NORMAL : HEADING_2, engine.resolver))} />
      <MarkTool engine={engine} mark="bold" />
      <MarkTool engine={engine} mark="italic" />
      <MarkTool engine={engine} mark="underline" />
      <MarkTool engine={engine} mark="strike" />
      <ListTools engine={engine} />
      <Tool icon={LinkIcon} label={t('rt.link')} pressed={state.link !== null} onClick={onLink} />
      <Tool icon={RemoveFormattingIcon} label={t('rt.clear')} onClick={() => engine.exec(clearFormatting)} />
    </div>
  )
}
