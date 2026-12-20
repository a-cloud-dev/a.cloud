import { useId, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import { useT } from '@/i18n'
import { cn } from '@/ui/cn'
import { CanvasViewport } from '@/ui/editor/CanvasViewport'
import { boxFrom, layerAt, boxEditable, viewportBox, visibleLayer } from './geometry'
import type { DesignAction, DesignBounds, DesignLayer, DesignPoint, DesignRender, DesignSnapshot, DesignTool } from './model'

type Props = {
  snapshot: DesignSnapshot
  render: DesignRender | null
  selected: DesignLayer | undefined
  tool: DesignTool
  editable: boolean
  authoring: boolean
  onText: (point: DesignPoint, returnFocus: SVGSVGElement) => void
  zoom: number
  pan: DesignPoint
  fitBounds: DesignBounds
  onPan: (next: DesignPoint) => void
  onSelect: (id: string | null) => void
  onAction: (action: DesignAction) => void
}

type Gesture =
  | { kind: 'draw'; shape: 'rectangle' | 'frame'; origin: DesignPoint; current: DesignPoint; view: DesignBounds }
  | { kind: 'move'; origin: DesignPoint; current: DesignPoint; layer: DesignLayer; view: DesignBounds }
  | { kind: 'resize'; anchor: DesignPoint; current: DesignPoint; layer: DesignLayer; view: DesignBounds }
  | { kind: 'pan'; origin: DesignPoint; before: DesignPoint; unit: number }

function world(event: PointerEvent<SVGSVGElement>): DesignPoint | null {
  const transform = event.currentTarget.getScreenCTM()
  if (!transform) return null
  const point = event.currentTarget.createSVGPoint()
  point.x = event.clientX
  point.y = event.clientY
  const { x, y } = point.matrixTransform(transform.inverse())
  return Number.isFinite(x) && Number.isFinite(y) ? { x, y } : null
}

function preview(gesture: Gesture | null, selected: DesignLayer | undefined): DesignBounds | undefined {
  if (gesture?.kind === 'draw') return boxFrom(gesture.origin, gesture.current)
  if (gesture?.kind === 'resize') return boxFrom(gesture.anchor, gesture.current)
  if (gesture?.kind === 'move') {
    const { bounds } = gesture.layer
    return { ...bounds, x: bounds.x + gesture.current.x - gesture.origin.x, y: bounds.y + gesture.current.y - gesture.origin.y }
  }
  return selected?.bounds
}

export function DesignCanvas({ snapshot, render, selected, tool, editable, authoring, onText, zoom, pan, fitBounds, onPan, onSelect, onAction }: Props) {
  const t = useT()
  const pattern = useId()
  const drag = useRef<Gesture | null>(null)
  const [active, setActive] = useState<Gesture | null>(null)
  const box = viewportBox(fitBounds, zoom, pan)
  const view = active && active.kind !== 'pan' ? active.view : box
  const drawn = preview(active, selected && visibleLayer(selected, snapshot.layers) ? selected : undefined)
  const selectedRect = boxEditable(selected, snapshot.layers, authoring)
  const handles = editable && (active?.kind === 'draw' || (selectedRect && !selected.rotation && Math.abs(selected.bounds.width - selected.width) < 0.1 && Math.abs(selected.bounds.height - selected.height) < 0.1))
  const corner = 7 / zoom

  function setGesture(next: Gesture | null) {
    drag.current = next
    setActive(next)
  }

  function pointerDown(event: PointerEvent<SVGSVGElement>) {
    if (!event.isPrimary || (event.button !== 0 && event.button !== 1)) return
    const here = world(event)
    if (!here) return
    event.currentTarget.focus()
    const begin = (next: Gesture) => {
      setGesture(next)
      event.currentTarget.setPointerCapture(event.pointerId)
      event.preventDefault()
    }
    if (tool === 'pan' || event.button === 1) {
      const matrix = event.currentTarget.getScreenCTM()
      const unit = matrix ? Math.hypot(matrix.a, matrix.b) : 1
      if (unit) begin({ kind: 'pan', origin: { x: event.clientX, y: event.clientY }, before: pan, unit })
    } else if ((tool === 'rectangle' || tool === 'frame') && editable) {
      begin({ kind: 'draw', shape: tool, origin: here, current: here, view: box })
    } else if (tool === 'text' && editable) {
      event.preventDefault()
      onText(here, event.currentTarget)
    } else {
      if (editable && selectedRect && !selected.rotation && visibleLayer(selected, snapshot.layers)) {
        const { bounds } = selected
        if (Math.abs(bounds.width - selected.width) < 0.1 && Math.abs(bounds.height - selected.height) < 0.1) {
          const unit = event.currentTarget.getScreenCTM()?.a || 1
          const tolerance = 10 / unit
          const point = [bounds.x, bounds.x + bounds.width].flatMap((x) => [bounds.y, bounds.y + bounds.height].map((y) => ({ x, y })))
            .find(({ x, y }) => Math.hypot(x - here.x, y - here.y) <= tolerance)
          if (point) {
            begin({
              kind: 'resize',
              anchor: { x: 2 * bounds.x + bounds.width - point.x, y: 2 * bounds.y + bounds.height - point.y },
              current: point,
              layer: selected,
              view: box,
            })
            return
          }
        }
      }
      const found = layerAt(snapshot.layers, here)
      onSelect(found?.id ?? null)
      if (editable && boxEditable(found, snapshot.layers, authoring)) begin({ kind: 'move', origin: here, current: here, layer: found, view: box })
    }
  }

  function pointerMove(event: PointerEvent<SVGSVGElement>) {
    const gesture = drag.current
    if (!gesture) return
    if (gesture.kind === 'pan') {
      onPan({
        x: gesture.before.x - (event.clientX - gesture.origin.x) / gesture.unit,
        y: gesture.before.y - (event.clientY - gesture.origin.y) / gesture.unit,
      })
      return
    }
    const here = world(event)
    if (here) setGesture({ ...gesture, current: here })
  }

  function pointerUp(event: PointerEvent<SVGSVGElement>) {
    const gesture = drag.current
    const here = world(event)
    cancel()
    if (!gesture || !here || gesture.kind === 'pan' || !editable) return
    if (gesture.kind === 'draw') {
      const shape = boxFrom(gesture.origin, here)
      if (shape.width > 2 && shape.height > 2) onAction({ op: gesture.shape === 'frame' ? 'frame.create' : 'rectangle.create', args: shape })
    } else if (gesture.kind === 'resize') {
      const shape = boxFrom(gesture.anchor, here)
      const { layer } = gesture
      if (shape.width > 2 && shape.height > 2) onAction({
        op: layer.kind === 'frame' ? 'frame.update' : 'rectangle.update',
        args: { id: layer.id, x: layer.x + shape.x - layer.bounds.x, y: layer.y + shape.y - layer.bounds.y, width: shape.width, height: shape.height },
      })
    } else {
      const { layer, origin } = gesture
      const dx = here.x - origin.x
      const dy = here.y - origin.y
      if (Math.hypot(dx, dy) > 1) onAction({ op: layer.kind === 'frame' ? 'frame.update' : 'rectangle.update', args: { id: layer.id, x: layer.x + dx, y: layer.y + dy } })
    }
  }

  function cancel() {
    setGesture(null)
  }

  function keys(event: KeyboardEvent<SVGSVGElement>) {
    if (event.key === 'Escape') {
      if (drag.current) cancel()
      else onSelect(null)
      return
    }
    if (event.key === 'Enter' && editable && (tool === 'text' || tool === 'frame')) {
      event.preventDefault()
      const x = view.x + view.width / 2
      const y = view.y + view.height / 2
      if (tool === 'text') onText({ x, y }, event.currentTarget)
      else {
        const width = Math.min(320, view.width * 0.65)
        const height = Math.min(220, view.height * 0.65)
        onAction({ op: 'frame.create', args: { x: x - width / 2, y: y - height / 2, width, height } })
      }
      return
    }
    const step = event.shiftKey ? 10 : 1
    const moves: Record<string, DesignPoint> = { ArrowLeft: { x: -step, y: 0 }, ArrowRight: { x: step, y: 0 }, ArrowUp: { x: 0, y: -step }, ArrowDown: { x: 0, y: step } }
    const delta = moves[event.key]
    if (!delta || !editable || !selectedRect) return
    event.preventDefault()
    onAction({ op: selected.kind === 'frame' ? 'frame.update' : 'rectangle.update', args: { id: selected.id, x: selected.x + delta.x, y: selected.y + delta.y } })
  }

  return (
    <CanvasViewport
      label={t('design.workspace.canvas')}
      viewBox={`${view.x} ${view.y} ${view.width} ${view.height}`}
      className={cn('touch-none', tool === 'pan' ? active ? 'cursor-grabbing' : 'cursor-grab' : tool === 'text' ? 'cursor-text' : (tool === 'rectangle' || tool === 'frame') && 'cursor-crosshair')}
      onPointerDown={pointerDown}
      onPointerMove={pointerMove}
      onPointerUp={pointerUp}
      onPointerCancel={cancel}
      onLostPointerCapture={cancel}
      onKeyDown={keys}
    >
      <defs>
        <pattern id={pattern} width="20" height="20" patternUnits="userSpaceOnUse"><circle cx="2" cy="2" r="0.8" className="fill-subtle opacity-45" /></pattern>
      </defs>
      <rect x={view.x - view.width} y={view.y - view.height} width={view.width * 3} height={view.height * 3} fill={`url(#${pattern})`} pointerEvents="none" />
      {render ? <image href={render.url} x={render.x} y={render.y} width={render.width} height={render.height} pointerEvents="none" /> : null}
      {drawn ? (
        <g aria-hidden pointerEvents="none">
          <rect {...drawn} fill="none" strokeWidth="1.5" vectorEffect="non-scaling-stroke" className="stroke-primary" />
          {handles && drawn.width > 0 && drawn.height > 0 ? [drawn.x, drawn.x + drawn.width].flatMap((x) => [drawn.y, drawn.y + drawn.height].map((y) => (
            <rect key={`${x}:${y}`} x={x - corner / 2} y={y - corner / 2} width={corner} height={corner} className="fill-background stroke-primary" strokeWidth="1.5" vectorEffect="non-scaling-stroke" />
          ))) : null}
        </g>
      ) : null}
    </CanvasViewport>
  )
}
