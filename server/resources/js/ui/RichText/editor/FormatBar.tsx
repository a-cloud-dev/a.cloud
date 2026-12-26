import { useSyncExternalStore } from 'react'
import { BoldIcon, ItalicIcon, LinkIcon, MessageSquarePlusIcon, RemoveFormattingIcon, StrikethroughIcon, UnderlineIcon, XIcon } from 'lucide-react'
import type { Rect } from '../../Popover'
import { FloatingToolbar } from '../../FloatingToolbar'
import { ToolbarButton } from '../../kit'
import { clearFormatting } from '../commands/clear'
import { setLink, toggle } from '../commands/marks'
import type { TextEngine } from '../engine/TextEngine'
import { useT } from '@/i18n'

type Props = { engine: TextEngine; editable: boolean; onLink: () => void; onComment?: () => void }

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

export function FormatBar({ engine, editable, onLink, onComment }: Props) {
  const t = useT()
  const state = useSyncExternalStore(engine.subscribe, engine.getToolbar, engine.getToolbar)
  const rect = state.hasSelection ? selectionRect(engine) : null
  const mark = (name: string) => () => void engine.exec(toggle(name))
  return (
    <FloatingToolbar open={rect !== null && !state.inTable && (editable || onComment !== undefined)} rect={rect} label={t('rt.format.label')}>
      <div data-typing-area className="contents">
        {editable ? (
          <>
            <ToolbarButton icon={BoldIcon} label={t('rt.bold')} shortcut="Ctrl+B" pressed={state.bold} onMouseDown={(event) => event.preventDefault()} onClick={mark('bold')} />
            <ToolbarButton icon={ItalicIcon} label={t('rt.italic')} shortcut="Ctrl+I" pressed={state.italic} onMouseDown={(event) => event.preventDefault()} onClick={mark('italic')} />
            <ToolbarButton icon={UnderlineIcon} label={t('rt.underline')} shortcut="Ctrl+U" pressed={state.underline} onMouseDown={(event) => event.preventDefault()} onClick={mark('underline')} />
            <ToolbarButton icon={StrikethroughIcon} label={t('rt.strike')} pressed={state.strike} onMouseDown={(event) => event.preventDefault()} onClick={mark('strike')} />
            <ToolbarButton icon={LinkIcon} label={t('rt.link')} shortcut="Ctrl+K" pressed={state.link !== null} onMouseDown={(event) => event.preventDefault()} onClick={onLink} />
            {state.link ? <ToolbarButton icon={XIcon} label={t('rt.unlink')} onMouseDown={(event) => event.preventDefault()} onClick={() => void engine.exec(setLink(null))} /> : null}
            <ToolbarButton icon={RemoveFormattingIcon} label={t('rt.clear')} onMouseDown={(event) => event.preventDefault()} onClick={() => void engine.exec(clearFormatting)} />
          </>
        ) : null}
        {onComment ? <ToolbarButton icon={MessageSquarePlusIcon} label={t('rt.comment')} onMouseDown={(event) => event.preventDefault()} onClick={onComment} /> : null}
      </div>
    </FloatingToolbar>
  )
}
