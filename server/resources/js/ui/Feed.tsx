import { useRef, type ReactNode } from 'react'
import { ArrowUpIcon } from 'lucide-react'
import { Button } from './Button'
import { movable } from './hooks/feedAnchor'
import { useFeed } from './hooks/useFeed'
import { useNearTop } from './hooks/useNearTop'

export type FeedItem = { key: string; divider: string } | { key: string; content: ReactNode }

export type FeedProps = {
  label: string
  items: readonly FeedItem[]
  stickToBottom?: boolean
  start?: { text: string; busy?: boolean } | null
  onReachStart?: () => void
  onSeen?: (key: string) => void
  scrollTo?: { key: string; turn: number } | null
  unreadFrom?: { key: string; divider: string; jump: string } | null
  onUnreadMissing?: () => void
}

type Row = FeedItem & { unread?: boolean }

const UNREAD = movable('unread')
const BUTTON_PX = 40
const NOTE_PX = 28

function Divider({ label, unread }: { label: string; unread: boolean }) {
  return (
    <div role="separator" data-unread={unread || undefined} aria-label={label} className="flex items-center gap-3 px-4 pt-3 text-xs">
      <span className="h-px flex-1 bg-border" />
      <span className={unread ? 'font-medium text-primary' : 'text-subtle'}>{label}</span>
      <span className="h-px flex-1 bg-border" />
    </div>
  )
}

function rowsOf(items: readonly FeedItem[], unreadFrom: FeedProps['unreadFrom']): Row[] {
  return items.flatMap<Row>((item) => {
    if ('divider' in item) return [{ key: movable(item.key), divider: item.divider }]
    return item.key === unreadFrom?.key ? [{ key: UNREAD, divider: unreadFrom.divider, unread: true }, item] : [item]
  })
}

function newestSeen(rows: readonly Row[], last: number): string | null {
  for (let index = last; index >= 0; index -= 1) {
    const row = rows[index]
    if (row && 'content' in row) return row.key
  }
  return null
}

export function Feed({ label, items, stickToBottom = false, start = null, onReachStart, onSeen, scrollTo = null, unreadFrom = null, onUnreadMissing }: FeedProps) {
  const ref = useRef<HTMLDivElement>(null)
  const rows = rowsOf(items, unreadFrom)
  const loaded = rows.some((row) => row.unread)
  const lead = start === null ? 0 : onReachStart ? BUTTON_PX : NOTE_PX
  const view = useFeed({
    ref,
    keys: rows.map((row) => row.key),
    stick: stickToBottom,
    lead,
    mark: loaded ? UNREAD : null,
    target: scrollTo,
    onSeen: (index) => {
      const key = newestSeen(rows, index)
      if (key !== null) onSeen?.(key)
    },
  })
  const load = () => (start?.busy ? undefined : onReachStart?.())
  useNearTop(ref, onReachStart !== undefined && !start?.busy, load)
  const missing = unreadFrom !== null && !loaded && onUnreadMissing !== undefined
  return (
    <div data-slot="feed" className="relative flex min-h-0 flex-1 flex-col">
      {missing || view.markAbove ? (
        <div className="absolute top-2 left-1/2 z-10 -translate-x-1/2">
          <Button variant="outlined" compact icon={ArrowUpIcon} className="bg-background shadow-xs" onClick={() => (missing ? onUnreadMissing() : view.reveal(UNREAD))}>
            {unreadFrom?.jump}
          </Button>
        </div>
      ) : null}
      <div ref={ref} aria-label={label} role="log" aria-live={view.atEnd ? 'polite' : 'off'} tabIndex={0} onKeyDown={view.page} className="scroll-thin min-h-0 flex-1 overflow-y-auto pb-2 outline-none [overflow-anchor:none] focus-visible:ring-2 focus-visible:ring-ring/40 focus-visible:ring-inset">
        <div className="relative" style={{ height: view.height }}>
          {start === null ? null : onReachStart ? (
            <div className="flex justify-center pt-3">
              <Button variant="outlined" compact disabled={start.busy} onClick={load}>
                {start.text}
              </Button>
            </div>
          ) : (
            <p className="truncate px-4 pt-3 text-center text-xs text-subtle">{start.text}</p>
          )}
          {view.rows.map(({ index, key, top }) => {
            const row = rows[index]
            if (!row) return null
            return (
              <div key={key} ref={view.measure} data-index={index} data-row={key} onFocus={view.hold} className="absolute inset-x-0" style={{ top }}>
                {'content' in row ? row.content : <Divider label={row.divider} unread={row.unread === true} />}
              </div>
            )
          })}
        </div>
      </div>
    </div>
  )
}
