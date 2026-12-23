import type { KeyboardEvent, PointerEvent } from 'react'
import { cn } from '../shadcn/utils'
import { SIGNAL_BG } from '../theme/signal'
import { HEIGHT, WIDTH, type GraphNode, type Place } from './types'

type Props = {
  node: GraphNode
  place: Place
  description: string
  describedBy: string
  lifted: boolean
  targeted: boolean
  movable: boolean
  linkable: boolean
  opens: boolean
  onDown: (event: PointerEvent<HTMLElement>, kind: 'node' | 'link') => void
  onKey: (event: KeyboardEvent) => void
  onFocus: () => void
  onBlur: () => void
  onOpen: () => void
}

export function Node({ node, place, description, describedBy, lifted, targeted, movable, linkable, opens, onDown, onKey, onFocus, onBlur, onOpen }: Props) {
  return (
    <div className="group/node contents">
      <button
        type="button"
        data-node={node.id}
        data-focus={`node:${node.id}`}
        aria-label={description}
        aria-describedby={describedBy}
        title={node.label}
        onPointerDown={(event) => onDown(event, 'node')}
        onKeyDown={onKey}
        onFocus={onFocus}
        onBlur={onBlur}
        onClick={(event) => {
          if (event.detail === 0) onOpen()
        }}
        className={cn(
          'peer absolute flex items-center gap-2 rounded-md border bg-card px-3 text-left text-sm font-medium shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring',
          targeted ? 'border-primary ring-2 ring-primary' : 'border-foreground/20 hover:border-primary',
          movable ? 'cursor-grab active:cursor-grabbing' : opens ? 'cursor-pointer' : 'cursor-default',
          lifted && 'shadow-lg',
        )}
        style={{ left: place.x, top: place.y, width: WIDTH, height: HEIGHT }}
      >
        <span aria-hidden className={cn('size-2.5 shrink-0 rounded-sm', SIGNAL_BG[node.signal ?? 'gray'])} />
        <span className="line-clamp-2 min-w-0 leading-4 break-words">{node.label}</span>
      </button>
      {linkable ? (
        <span
          aria-hidden
          data-link={node.id}
          className="absolute size-3.5 -translate-x-1/2 -translate-y-1/2 cursor-crosshair rounded-full border-2 border-primary bg-background opacity-0 group-hover/node:opacity-100 peer-focus:opacity-100 pointer-coarse:pointer-events-none pointer-coarse:size-5 pointer-coarse:peer-focus:pointer-events-auto"
          style={{ left: place.x + WIDTH, top: place.y + HEIGHT / 2 }}
          onPointerDown={(event) => onDown(event, 'link')}
        />
      ) : null}
    </div>
  )
}
