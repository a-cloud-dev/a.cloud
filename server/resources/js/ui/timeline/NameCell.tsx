import { GripVerticalIcon } from 'lucide-react'
import type { KeyboardEvent, PointerEvent } from 'react'
import { useT } from '@/i18n'
import { ExpandButton } from '../StateButtons'
import { cn } from '../shadcn/utils'
import { SIGNAL_BG } from '../theme/signal'
import type { Line } from './rows'
import { type TimelineRow } from './types'

type Props = { line: Line<TimelineRow>; width: number; indent: number; open: boolean; active: boolean; onFold: () => void; onOpen?: () => void; onKey: (event: KeyboardEvent) => void; onGrab?: (event: PointerEvent<HTMLElement>, grip: boolean) => void; target: boolean }

export function NameCell({ line, width, indent, open, active, onFold, onOpen, onKey, onGrab, target }: Props) {
  const t = useT()
  const { row, depth, parent } = line
  return (
    <div
      role="rowheader"
      data-target={target || undefined}
      onPointerDown={onGrab ? (event) => onGrab(event, false) : undefined}
      className={cn('sticky left-0 z-20 flex shrink-0 items-center gap-1 border-r border-border pr-1 sm:pr-2', target ? 'bg-selected ring-2 ring-primary ring-inset' : 'bg-background group-hover/row:bg-muted')}
      style={{ width, paddingLeft: 4 + depth * indent }}
    >
      {parent ? (
        <ExpandButton open={open} label={t(open ? 'plugin.timeline.fold' : 'plugin.timeline.unfold', { title: row.title })} onClick={onFold} />
      ) : (
        <span aria-hidden className="w-2 shrink-0 sm:w-7" />
      )}
      {row.signal ? <span aria-hidden className={cn('size-2 shrink-0 rounded-sm', SIGNAL_BG[row.signal])} /> : null}
      <button
        type="button"
        data-focus={`${row.id}:name`}
        tabIndex={active ? 0 : -1}
        aria-disabled={onOpen ? undefined : true}
        onClick={onOpen}
        onKeyDown={onKey}
        title={row.title}
        style={{ scrollMarginTop: 'var(--timeline-head)' }}
        className={cn('h-full min-w-0 flex-1 truncate rounded-sm text-left text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring/60 focus-visible:ring-inset', onOpen ? 'cursor-pointer hover:underline' : 'cursor-default', depth === 0 && parent && 'font-medium')}
      >
        {row.title}
      </button>
      {onGrab ? (
        <span
          aria-hidden
          data-grip
          className="hidden shrink-0 touch-none self-stretch px-0.5 text-subtle pointer-coarse:flex pointer-coarse:items-center"
          onPointerDown={(event) => {
            event.stopPropagation()
            onGrab(event, true)
          }}
        >
          <GripVerticalIcon className="size-4" />
        </span>
      ) : null}
    </div>
  )
}
