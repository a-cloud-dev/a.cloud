import { Fragment, memo, useSyncExternalStore } from 'react'
import { useT } from '@/i18n'
import { cn } from '../cn'
import { SIGNAL_BG } from '../theme/signal'
import { useScheduleText } from './context'
import { sameEntry, spokenTitle } from './items'
import type { MachineStore } from './machineStore'
import type { Block } from './dayLayout'
import { MIN_BLOCK_PX } from './geometry'
import { AlsoBars, CheckMark, chipClass, EntryIcon } from './chip'

const COMPACT_PX = 36
const LINE_PX = 16
const TEXT_TOP_PX = 2
const NARROW_PX = 80

type Props = {
  block: Block
  hourHeight: number
  columnPx: number
  tabbable: boolean
  selected: boolean
  store: MachineStore
}

function sameBlock(a: Block, b: Block): boolean {
  return a.day === b.day && a.startMinute === b.startMinute && a.endMinute === b.endMinute && a.left === b.left && a.width === b.width && a.continuesBefore === b.continuesBefore && a.continuesAfter === b.continuesAfter && a.clearUntil === b.clearUntil && a.item.isPast === b.item.isPast && sameEntry(a.item.entry, b.item.entry)
}

function sameProps(a: Props, b: Props): boolean {
  return a.hourHeight === b.hourHeight && a.columnPx === b.columnPx && a.tabbable === b.tabbable && a.selected === b.selected && a.store === b.store && sameBlock(a.block, b.block)
}

export const EntryBlock = memo(function EntryBlock({ block, hourHeight, columnPx, tabbable, selected, store }: Props) {
  const { fmt } = useScheduleText()
  const t = useT()
  const { item } = block
  const { entry } = item
  const dragging = useSyncExternalStore(
    store.subscribe,
    () => {
      const state = store.get()
      return (state.kind === 'moving' || state.kind === 'resizing') && state.id === item.key
    },
    () => false,
  )
  const top = (block.startMinute / 60) * hourHeight
  const height = Math.max(MIN_BLOCK_PX, ((block.endMinute - block.startMinute) / 60) * hourHeight - 1)
  const compact = height < COMPACT_PX
  const clear = block.clearUntil < block.endMinute ? ((block.clearUntil - block.startMinute) / 60) * hourHeight : height
  const lines = Math.max(1, Math.floor((clear - TEXT_TOP_PX) / LINE_PX))
  const narrow = columnPx < NARROW_PX
  const hasTime = !narrow && (compact ? clear >= height : lines > 1)
  const wraps = !compact && !narrow && lines > 1
  const titleLines = hasTime ? Math.max(1, lines - 1) : lines
  const style = {
    top,
    height,
    left: `${block.left * 100}%`,
    width: `calc(${block.width * 100}% - 3px)`,
  }
  const title = entry.title || t('plugin.calendar.untitled')
  const range = fmt.timeRange(item.startMs, item.endMs)
  const shown = compact ? fmt.time(item.startMs) : range
  const spoken = [title, compact ? `${shown} – ${fmt.time(item.endMs)}` : range, entry.detail].filter(Boolean).join(', ')
  const line = { lineHeight: `${Math.min(height, clear)}px` }
  const canResize = entry.editable && entry.check === undefined
  const bufferBefore = ((entry.bufferMinutes ?? 0) / 60) * hourHeight
  return (
    <Fragment>
      {bufferBefore > 0 && !block.continuesBefore ? (
        <div className={cn('absolute rounded-sm opacity-25', SIGNAL_BG[entry.color])} style={{ top: top - bufferBefore, height: bufferBefore, left: style.left, width: style.width }} aria-hidden="true" />
      ) : null}
      <div
        role="button"
        tabIndex={tabbable ? 0 : -1}
        className={cn(chipClass(item, selected, dragging), 'group/ev touch-pan-y px-1.5 text-xs leading-4', compact ? 'flex flex-wrap content-start gap-x-1 py-0' : 'pt-0.5', narrow && 'px-1')}
        style={style}
        data-occ={item.key}
        data-focus={item.key}
        aria-label={spokenTitle({ ...entry, title: spoken }, t)}
        aria-pressed={selected}
        title={`${title}\n${range}`}
      >
        {canResize && !block.continuesBefore ? <div className="absolute inset-x-0 top-0 z-1 h-1.5 cursor-ns-resize" data-handle="start" /> : null}
        <div className={compact ? 'contents' : 'overflow-hidden'} style={compact ? undefined : { maxHeight: lines * LINE_PX }}>
          <span className={cn('block truncate font-medium', wraps && 'whitespace-normal', compact && 'max-w-full')} style={compact ? line : wraps ? { display: '-webkit-box', WebkitBoxOrient: 'vertical', WebkitLineClamp: titleLines } : undefined}>
            {entry.check ? <CheckMark check={entry.check} /> : null}
            <EntryIcon icon={entry.icon} />
            {title}
          </span>
          {hasTime ? <span className={cn('block truncate', compact && 'flex-none')} style={compact ? line : undefined}>{` ${shown}`}</span> : null}
          {hasTime && wraps && entry.detail ? <span className="block truncate">{` ${entry.detail}`}</span> : null}
        </div>
        <AlsoBars signals={entry.also} />
        {canResize && !block.continuesAfter ? (
          <div className="absolute inset-x-0 bottom-0 z-1 h-1.5 cursor-ns-resize" data-handle="end">
            <span className="absolute bottom-0.5 left-1/2 hidden h-0.5 w-4 -translate-x-1/2 rounded-sm bg-current opacity-60 group-hover/ev:block" />
          </div>
        ) : null}
      </div>
    </Fragment>
  )
}, sameProps)
