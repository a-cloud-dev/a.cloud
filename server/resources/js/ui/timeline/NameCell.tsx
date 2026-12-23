import type { KeyboardEvent } from 'react'
import { ExpandButton } from '../StateButtons'
import { cn } from '../shadcn/utils'
import { SIGNAL_BG } from '../theme/signal'
import type { Line } from './rows'
import { HEAD, type TimelineRow, type TimelineTexts } from './types'

type Props = { line: Line<TimelineRow>; width: number; indent: number; open: boolean; active: boolean; texts: TimelineTexts; onFold: () => void; onOpen?: () => void; onKey: (event: KeyboardEvent) => void }

export function NameCell({ line, width, indent, open, active, texts, onFold, onOpen, onKey }: Props) {
  const { row, depth, parent } = line
  return (
    <div role="rowheader" className="sticky left-0 z-20 flex shrink-0 items-center gap-1 border-r border-border bg-background pr-1 sm:pr-2 group-hover/row:bg-muted" style={{ width, paddingLeft: 4 + depth * indent }}>
      {parent ? (
        <ExpandButton open={open} label={open ? texts.fold(row.title) : texts.unfold(row.title)} onClick={onFold} />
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
        style={{ scrollMarginTop: HEAD }}
        className={cn('h-full min-w-0 flex-1 truncate rounded-sm text-left text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring/60 focus-visible:ring-inset', onOpen ? 'cursor-pointer hover:underline' : 'cursor-default', depth === 0 && parent && 'font-medium')}
      >
        {row.title}
      </button>
    </div>
  )
}
