import { useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import { useStoredValue, writeStored } from './hooks/useStoredValue'

const STORAGE_PREFIX = 'acloud.pane.'
const MIN_MAIN_PX = 320
const KEYBOARD_STEP_PX = 16

export function clampPaneWidth(value: number, minWidth: number, maxWidth: number, viewportWidth?: number): number {
  const effectiveViewport = viewportWidth ?? (typeof window === 'undefined' ? undefined : window.innerWidth)
  const viewportLimit = effectiveViewport === undefined ? maxWidth : Math.max(minWidth, Math.min(maxWidth, effectiveViewport - MIN_MAIN_PX))
  return Math.round(Math.min(viewportLimit, Math.max(minWidth, value)))
}

export function parsePaneWidth(raw: string, fallback: number, minWidth: number, maxWidth: number): number {
  const parsed = Number.parseInt(raw, 10)
  if (!Number.isFinite(parsed)) return fallback
  return Math.min(maxWidth, Math.max(minWidth, parsed))
}

export function paneStorageKey(storageKey: string): string {
  return `${STORAGE_PREFIX}${storageKey}`
}

export function usePaneWidth(storageKey: string, defaultWidth: number, minWidth: number, maxWidth: number): number {
  const stored = useStoredValue(paneStorageKey(storageKey), '')
  return parsePaneWidth(stored, defaultWidth, minWidth, maxWidth)
}

type ResizeConfig = {
  storageKey: string
  side: 'left' | 'right'
  defaultWidth: number
  minWidth: number
  maxWidth: number
  disabled: boolean
}

export function usePaneResize({ storageKey, side, defaultWidth, minWidth, maxWidth, disabled }: ResizeConfig) {
  const key = paneStorageKey(storageKey)
  const persisted = usePaneWidth(storageKey, defaultWidth, minWidth, maxWidth)
  const [dragWidth, setDragWidth] = useState<number | null>(null)
  const drag = useRef<{ pointerId: number; startX: number; startWidth: number } | null>(null)
  const width = dragWidth ?? persisted

  const finishDrag = (target: HTMLDivElement, commit: number | null) => {
    const active = drag.current
    if (!active) return
    drag.current = null
    if (target.hasPointerCapture(active.pointerId)) target.releasePointerCapture(active.pointerId)
    document.body.style.cursor = ''
    document.body.style.userSelect = ''
    setDragWidth(null)
    if (commit !== null) writeStored(key, String(commit))
  }

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (disabled || event.button !== 0) return
    event.preventDefault()
    event.currentTarget.setPointerCapture(event.pointerId)
    drag.current = { pointerId: event.pointerId, startX: event.clientX, startWidth: width }
    document.body.style.cursor = 'col-resize'
    document.body.style.userSelect = 'none'
    setDragWidth(width)
  }

  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const active = drag.current
    if (!active || active.pointerId !== event.pointerId) return
    const delta = side === 'left' ? event.clientX - active.startX : active.startX - event.clientX
    setDragWidth(clampPaneWidth(active.startWidth + delta, minWidth, maxWidth))
  }

  const onPointerUp = (event: PointerEvent<HTMLDivElement>) => {
    const active = drag.current
    if (!active || active.pointerId !== event.pointerId) return
    const delta = side === 'left' ? event.clientX - active.startX : active.startX - event.clientX
    finishDrag(event.currentTarget, clampPaneWidth(active.startWidth + delta, minWidth, maxWidth))
  }

  const onPointerCancel = (event: PointerEvent<HTMLDivElement>) => finishDrag(event.currentTarget, null)

  const onDoubleClick = () => writeStored(key, String(defaultWidth))

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'Home') {
      event.preventDefault()
      writeStored(key, String(defaultWidth))
      return
    }
    const growKey = side === 'left' ? 'ArrowRight' : 'ArrowLeft'
    const shrinkKey = side === 'left' ? 'ArrowLeft' : 'ArrowRight'
    if (event.key === growKey) {
      event.preventDefault()
      writeStored(key, String(clampPaneWidth(width + KEYBOARD_STEP_PX, minWidth, maxWidth)))
    } else if (event.key === shrinkKey) {
      event.preventDefault()
      writeStored(key, String(clampPaneWidth(width - KEYBOARD_STEP_PX, minWidth, maxWidth)))
    }
  }

  return {
    width,
    dragging: dragWidth !== null,
    handleProps: { onPointerDown, onPointerMove, onPointerUp, onPointerCancel, onDoubleClick, onKeyDown },
  }
}
