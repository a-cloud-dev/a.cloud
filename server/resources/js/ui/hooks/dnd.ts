import { useState, type DragEvent } from 'react'
import { later } from '../timers'

export const ENTRY_DRAG_TYPE = 'application/x-acloud-entries'

let dragging: readonly number[] = []

export function draggedIds(): readonly number[] {
  return dragging
}

export function showDragLabel(event: DragEvent, label: string, count = 1): void {
  const ghost = document.createElement('div')
  ghost.textContent = label
  if (count > 1) {
    const badge = document.createElement('span')
    badge.dataset.dragCount = ''
    badge.textContent = String(count)
    badge.style.cssText = 'display:inline-block;min-width:18px;margin-left:8px;padding:0 5px;border-radius:var(--radius-lg);background:#fff;color:#0b57d0;text-align:center'
    ghost.append(badge)
  }
  ghost.style.cssText =
    'position:fixed;top:-100px;left:-100px;padding:8px 14px;border-radius:6px;background:#0b57d0;color:#fff;font:500 13px system-ui;box-shadow:0 2px 6px rgba(0,0,0,.3)'
  document.body.append(ghost)
  event.dataTransfer.setDragImage(ghost, 12, 12)
  later(() => ghost.remove(), 0)
}

export function beginEntryDrag(event: DragEvent, ids: readonly number[], label: string): void {
  dragging = ids
  event.dataTransfer.effectAllowed = 'copyMove'
  event.dataTransfer.setData(ENTRY_DRAG_TYPE, ids.join(','))
  showDragLabel(event, label)
}

export function endEntryDrag(): void {
  dragging = []
}

export function isEntryDrag(event: DragEvent): boolean {
  return event.dataTransfer.types.includes(ENTRY_DRAG_TYPE)
}

export function isFileDrag(event: DragEvent): boolean {
  return event.dataTransfer.types.includes('Files') && !isEntryDrag(event)
}

type DropOptions = {
  onEntries?: (ids: readonly number[]) => void
  onFiles?: (transfer: DataTransfer) => void
  enabled?: boolean
}

export function useDropTarget({ onEntries, onFiles, enabled = true }: DropOptions) {
  const [depth, setDepth] = useState(0)
  const accepts = (event: DragEvent) => enabled && ((onEntries && isEntryDrag(event)) || (onFiles && isFileDrag(event)))
  return {
    isOver: depth > 0,
    bind: {
      onDragEnter: (event: DragEvent) => {
        if (!accepts(event)) return
        event.preventDefault()
        setDepth((value) => value + 1)
      },
      onDragOver: (event: DragEvent) => {
        if (!accepts(event)) return
        event.preventDefault()
        event.dataTransfer.dropEffect = isEntryDrag(event) ? 'move' : 'copy'
      },
      onDragLeave: (event: DragEvent) => {
        if (!accepts(event)) return
        setDepth((value) => Math.max(0, value - 1))
      },
      onDrop: (event: DragEvent) => {
        if (!accepts(event)) return
        event.preventDefault()
        event.stopPropagation()
        setDepth(0)
        if (isEntryDrag(event)) onEntries?.(dragging)
        else onFiles?.(event.dataTransfer)
      },
    },
  }
}
