import { LinkIcon, MessageSquarePlusIcon, RemoveFormattingIcon, XIcon } from 'lucide-react'
import type { Rect } from '../../Popover'
import { FloatingToolbar } from '../../FloatingToolbar'
import { clearFormatting } from '../commands/clear'
import { setLink } from '../commands/marks'
import type { TextEngine } from '../engine/TextEngine'
import { MarkTool, Tool, useToolbar } from '../Tools'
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
  const state = useToolbar(engine)
  const rect = state.hasSelection ? selectionRect(engine) : null
  return (
    <FloatingToolbar open={rect !== null && !state.inTable && (editable || onComment !== undefined)} rect={rect} label={t('rt.format.label')}>
      <div data-typing-area className="contents">
        {editable ? (
          <>
            <MarkTool engine={engine} mark="bold" shortcut="Ctrl+B" />
            <MarkTool engine={engine} mark="italic" shortcut="Ctrl+I" />
            <MarkTool engine={engine} mark="underline" shortcut="Ctrl+U" />
            <MarkTool engine={engine} mark="strike" />
            <Tool icon={LinkIcon} label={t('rt.link')} shortcut="Ctrl+K" pressed={state.link !== null} onClick={onLink} />
            {state.link ? <Tool icon={XIcon} label={t('rt.unlink')} onClick={() => void engine.exec(setLink(null))} /> : null}
            <Tool icon={RemoveFormattingIcon} label={t('rt.clear')} onClick={() => void engine.exec(clearFormatting)} />
          </>
        ) : null}
        {onComment ? <Tool icon={MessageSquarePlusIcon} label={t('rt.comment')} onClick={onComment} /> : null}
      </div>
    </FloatingToolbar>
  )
}
