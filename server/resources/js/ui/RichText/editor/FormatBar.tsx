import { useSyncExternalStore } from 'react'
import { BoldIcon, ItalicIcon, LinkIcon, MessageSquarePlusIcon, RemoveFormattingIcon, StrikethroughIcon, UnderlineIcon, XIcon } from 'lucide-react'
import type { Rect } from '../../Floating'
import { FloatingToolbar } from '../../FloatingToolbar'
import { Icon } from '../../Icon'
import { ToolbarButton } from '../../kit'
import { clearFormatting } from '../commands/clear'
import { setLink, toggle } from '../commands/marks'
import type { TextEngine } from '../engine/TextEngine'
import { useLabels } from '../labels'

type Props = { engine: TextEngine; onLink: () => void; onComment?: () => void }

function selectionRect(engine: TextEngine): Rect | null {
  const view = engine.getView()
  if (!view || (!engine.isReadOnly() && !view.hasFocus())) return null
  const { from, to, empty } = view.state.selection
  if (empty) return null
  const start = view.coordsAtPos(from)
  const end = view.coordsAtPos(to)
  const left = Math.min(start.left, end.left)
  return { left, top: start.top, width: Math.max(1, Math.abs(end.right - start.left)), height: Math.max(1, start.bottom - start.top) }
}

export function FormatBar({ engine, onLink, onComment }: Props) {
  const t = useLabels()
  const state = useSyncExternalStore(engine.subscribe, engine.getToolbar, engine.getToolbar)
  const rect = state.hasSelection ? selectionRect(engine) : null
  const mark = (name: string) => () => void engine.exec(toggle(name))
  return (
    <FloatingToolbar open={rect !== null && !state.inTable} rect={rect} label={t('format.label')}>
      <ToolbarButton icon={<Icon icon={BoldIcon} size={20} />} label={t('bold')} shortcut="Ctrl+B" pressed={state.bold} onMouseDown={(event) => event.preventDefault()} onClick={mark('bold')} />
      <ToolbarButton icon={<Icon icon={ItalicIcon} size={20} />} label={t('italic')} shortcut="Ctrl+I" pressed={state.italic} onMouseDown={(event) => event.preventDefault()} onClick={mark('italic')} />
      <ToolbarButton icon={<Icon icon={UnderlineIcon} size={20} />} label={t('underline')} shortcut="Ctrl+U" pressed={state.underline} onMouseDown={(event) => event.preventDefault()} onClick={mark('underline')} />
      <ToolbarButton icon={<Icon icon={StrikethroughIcon} size={20} />} label={t('strike')} pressed={state.strike} onMouseDown={(event) => event.preventDefault()} onClick={mark('strike')} />
      <ToolbarButton icon={<Icon icon={LinkIcon} size={20} />} label={t('link')} shortcut="Ctrl+K" pressed={state.link !== null} onMouseDown={(event) => event.preventDefault()} onClick={onLink} />
      {state.link ? <ToolbarButton icon={<Icon icon={XIcon} size={20} />} label={t('unlink')} onMouseDown={(event) => event.preventDefault()} onClick={() => void engine.exec(setLink(null))} /> : null}
      <ToolbarButton icon={<Icon icon={RemoveFormattingIcon} size={20} />} label={t('clear')} onMouseDown={(event) => event.preventDefault()} onClick={() => void engine.exec(clearFormatting)} />
      {onComment ? <ToolbarButton icon={<Icon icon={MessageSquarePlusIcon} size={20} />} label={t('comment')} onMouseDown={(event) => event.preventDefault()} onClick={onComment} /> : null}
    </FloatingToolbar>
  )
}
