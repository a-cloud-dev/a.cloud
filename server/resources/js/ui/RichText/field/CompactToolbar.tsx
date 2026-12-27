import { useT } from '@/i18n'
import { HeadingIcon, LinkIcon, Redo2Icon, RemoveFormattingIcon, Undo2Icon } from 'lucide-react'
import { clearFormatting } from '../commands/clear'
import { HEADING_2, NORMAL, setStyle } from '../commands/styles'
import type { TextEngine } from '../engine/TextEngine'
import { ToolRow } from '../ToolRow'
import { listItems, markItems, useToolbar } from '../Tools'

type Props = { engine: TextEngine; onLink: () => void; history: boolean }

export function CompactToolbar({ engine, onLink, history }: Props) {
  const t = useT()
  const state = useToolbar(engine)
  const heading = state.style.level !== null
  const steps = [
    { id: 'undo', icon: Undo2Icon, label: t('rt.undo'), disabled: !state.canUndo, onClick: () => void engine.undo() },
    { id: 'redo', icon: Redo2Icon, label: t('rt.redo'), disabled: !state.canRedo, onClick: () => void engine.redo() },
  ]
  return (
    <ToolRow
      className="px-1 py-0.5"
      items={[
        ...(history ? steps : []),
        { id: 'heading', icon: HeadingIcon, label: t('rt.slash.h2'), pressed: heading, onClick: () => void engine.exec(setStyle(heading ? NORMAL : HEADING_2, engine.resolver)) },
        ...markItems(engine, t, {}, ['bold', 'italic', 'underline', 'strike']),
        ...listItems(engine, t),
        { id: 'link', icon: LinkIcon, label: t('rt.link'), pressed: state.link !== null, onClick: onLink },
        { id: 'clear', icon: RemoveFormattingIcon, label: t('rt.clear'), onClick: () => void engine.exec(clearFormatting) },
      ]}
    />
  )
}
