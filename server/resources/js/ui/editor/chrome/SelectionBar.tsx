import { useSyncExternalStore } from 'react'
import { ToolbarButton } from '@/ui/kit'
import type { EngineSession } from '../engine/session'
import type { SelectionBox } from '../engine/types'
import { execute, isBlocked, shortcutLabel, type Runner } from '../model/commandModel'
import type { PageLayout } from '../viewport/layout'

type Props = {
  session: EngineSession
  runner: Runner
  apple: boolean
  selection: readonly SelectionBox[]
  layout: PageLayout
  css: number
}

const BAR_HEIGHT = 36
const BAR_GAP = 8
const HALF_MIN = 96

function anchorOf(selection: readonly SelectionBox[], layout: PageLayout, css: number): { left: number; top: number } | null {
  const first = selection[0]
  if (!first) return null
  const slot = layout.slots[first.page]
  if (!slot) return null
  let minX = first.x
  let maxX = first.x + first.w
  let minY = first.y
  let maxY = first.y + first.h
  for (const box of selection) {
    if (box.page !== first.page) continue
    if (box.x < minX) minX = box.x
    if (box.x + box.w > maxX) maxX = box.x + box.w
    if (box.y < minY) minY = box.y
    if (box.y + box.h > maxY) maxY = box.y + box.h
  }
  const center = slot.left + ((minX + maxX) / 2) * css
  const left = Math.max(HALF_MIN, Math.min(layout.width - HALF_MIN, center))
  const above = slot.top + minY * css - BAR_HEIGHT - BAR_GAP
  const top = above >= 8 ? above : slot.top + maxY * css + BAR_GAP
  return { left, top }
}

export function SelectionBar({ session, runner, apple, selection, layout, css }: Props) {
  const commands = useSyncExternalStore(session.subscribe, session.commands, session.commands)
  const ids = runner.adapter.floating
  if (!ids || ids.length === 0 || runner.readOnly) return null
  const anchor = anchorOf(selection, layout, css)
  if (!anchor) return null
  const tools = ids.flatMap((id) => {
    const command = commands.find((candidate) => candidate.id === id)
    const Glyph = runner.adapter.icons[id]
    return command && Glyph !== undefined ? [{ command, Glyph }] : []
  })
  if (tools.length === 0) return null
  return (
    <div
      role="toolbar"
      aria-label={runner.labels.selectionFormatting}
      data-testid="selection-toolbar"
      className="absolute z-20 flex -translate-x-1/2 items-center gap-0.5 rounded-md bg-popover px-1 py-0.5 text-popover-foreground shadow-md ring-1 ring-border print:hidden"
      style={{ left: anchor.left, top: anchor.top }}
      onMouseDown={(event) => {
        event.preventDefault()
        event.stopPropagation()
      }}
      onPointerDown={(event) => event.stopPropagation()}
    >
      {tools.map(({ command, Glyph }) => (
        <ToolbarButton
          key={command.id}
          label={runner.labels.command(command.id, command.label)}
          shortcut={shortcutLabel(command, apple)}
          icon={<Glyph className="size-4" />}
          pressed={runner.adapter.checked(runner.format, command.id)}
          disabled={isBlocked(command, runner.readOnly, runner.collab)}
          onClick={execute(runner, command)}
        />
      ))}
    </div>
  )
}
