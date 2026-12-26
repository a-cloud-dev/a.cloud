import type { KeyboardEvent, PointerEvent } from 'react'
import { useT } from '@/i18n'
import { cn } from '../shadcn/utils'
import { Days } from './Days'
import { rangeText, type Drag, type TimelineFormat, type TimelineRow } from './types'
import type { Span } from './time'

const NARROWEST = 10

type Props = {
  row: TimelineRow
  span: Span | null
  from: number
  dayWidth: number
  column: number
  active: boolean
  targeted: boolean
  draft: boolean
  drawing: boolean
  format: TimelineFormat
  describedBy: string
  movable: boolean
  linkable: boolean
  onDown: (event: PointerEvent<HTMLElement>, drag: Drag) => void
  onKey: (event: KeyboardEvent) => void
  onCreate: () => void
  onOpen?: () => void
  onBlur: () => void
}

function Handle({ edge, onDown }: { edge: 'start' | 'end'; onDown: Props['onDown'] }) {
  return (
    <span
      aria-hidden
      data-edge={edge}
      className={cn('absolute inset-y-0 flex w-2 cursor-ew-resize touch-none items-center justify-center opacity-0 group-hover/bar:opacity-100 group-focus-visible/bar:opacity-100 pointer-coarse:w-4 pointer-coarse:pointer-events-none pointer-coarse:group-focus/bar:pointer-events-auto pointer-coarse:group-focus/bar:opacity-100', edge === 'start' ? 'left-0' : 'right-0')}
      onPointerDown={(event) => onDown(event, edge)}
    >
      <span className="h-2.5 w-0.5 rounded-full bg-foreground/60" />
    </span>
  )
}

export function Track({ row, span, from, dayWidth, column, active, targeted, draft, drawing, format, describedBy, movable, linkable, onDown, onKey, onCreate, onOpen, onBlur }: Props) {
  const t = useT()
  if (!span || drawing) {
    return movable ? (
      <>
        {span ? (
          <>
            <span aria-hidden className="pointer-events-none absolute top-2 h-5 rounded-sm bg-primary/30 ring-2 ring-primary" style={{ left: (span.start - from) * dayWidth, width: (span.end + 1 - span.start) * dayWidth }} />
            <Days span={span} left={(span.start - from) * dayWidth} width={(span.end + 1 - span.start) * dayWidth} format={format} />
          </>
        ) : null}
        <button
        type="button"
        data-focus={`${row.id}:bar`}
        aria-label={t('plugin.timeline.draw', { title: row.title })}
        aria-describedby={describedBy}
        tabIndex={active ? 0 : -1}
        onPointerDown={(event) => onDown(event, 'draw')}
        onClick={(event) => {
          if (event.detail === 0) onCreate()
          else event.currentTarget.focus()
        }}
        onKeyDown={onKey}
        style={{ scrollMarginTop: 'var(--timeline-head)', scrollMarginLeft: column }}
        className="absolute inset-y-1 inset-x-0 cursor-crosshair touch-pan-y rounded-sm pointer-coarse:touch-auto pointer-coarse:focus:touch-none outline-none focus-visible:ring-2 focus-visible:ring-ring/60 focus-visible:ring-inset"
        />
      </>
    ) : null
  }
  const left = (span.start - from) * dayWidth
  const width = Math.max((span.end + 1 - span.start) * dayWidth, NARROWEST)
  const done = row.progress === undefined ? '' : `, ${format.percent(row.progress)}`
  const color = `var(--signal-${row.signal ?? 'blue'})`
  return (
    <>
      {draft ? <Days span={span} left={left} width={width} format={format} /> : null}
      <div
        role="button"
        data-bar={row.id}
        data-focus={`${row.id}:bar`}
        aria-label={`${row.title}, ${rangeText(format, span)}${done}`}
        aria-describedby={describedBy}
        tabIndex={active ? 0 : -1}
        title={`${row.title}\n${rangeText(format, span)}${done}`}
        onPointerDown={(event) => onDown(event, 'move')}
        onKeyDown={onKey}
        onBlur={onBlur}
        onClick={(event) => {
          if (event.detail === 0 || !movable) onOpen?.()
          else event.currentTarget.focus()
        }}
        className={cn(
          'group/bar absolute top-2 h-5 rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background',
          movable ? 'cursor-grab touch-none pointer-coarse:focus:ring-2 pointer-coarse:focus:ring-ring pointer-coarse:touch-auto pointer-coarse:focus:touch-none active:cursor-grabbing' : onOpen && 'cursor-pointer',
          (targeted || draft) && 'ring-2 ring-primary',
        )}
        style={{ left, width, scrollMarginTop: 'var(--timeline-head)', scrollMarginLeft: column, backgroundColor: `color-mix(in srgb, ${color} 36%, var(--background))` }}
      >
        {row.progress ? <span aria-hidden className="pointer-events-none absolute inset-y-0 left-0 rounded-sm" style={{ width: `${row.progress * 100}%`, backgroundColor: color }} /> : null}
        {movable ? (
          <>
            <Handle edge="start" onDown={onDown} />
            <Handle edge="end" onDown={onDown} />
          </>
        ) : null}
        {linkable ? (
          <span
            aria-hidden
            data-edge="link"
            className="absolute top-1/2 left-full ml-0.5 size-3 -translate-y-1/2 cursor-crosshair touch-none rounded-full border-2 border-primary bg-background opacity-0 group-hover/bar:opacity-100 group-focus-visible/bar:opacity-100 pointer-coarse:size-4 pointer-coarse:pointer-events-none pointer-coarse:group-focus/bar:pointer-events-auto pointer-coarse:group-focus/bar:opacity-100"
            onPointerDown={(event) => onDown(event, 'link')}
          />
        ) : null}
      </div>
    </>
  )
}
