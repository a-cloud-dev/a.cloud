import { Fragment, memo, useSyncExternalStore } from 'react'
import { useT } from '@/i18n'
import { cn } from '../cn'
import { SIGNAL_BG } from '../theme/signal'
import type { FocusRegistry } from '../hooks/useFocusRegistry'
import { useScheduleText } from './context'
import { sameEntry } from './items'
import type { MachineStore } from './machineStore'
import type { Block } from './dayLayout'
import { MIN_BLOCK_PX } from './geometry'
import { chipClass, SignalBar } from './chip'

type Props = {
  block: Block
  hourHeight: number
  columnPx: number
  tabbable: boolean
  selected: boolean
  store: MachineStore
  register: FocusRegistry['register']
}

const MAX_SIDE_BY_SIDE = 3
const CASCADE_STEP_PX = 26

function sameBlock(a: Block, b: Block): boolean {
  return a.day === b.day && a.startMinute === b.startMinute && a.endMinute === b.endMinute && a.column === b.column && a.columns === b.columns && a.span === b.span && a.continuesBefore === b.continuesBefore && a.continuesAfter === b.continuesAfter && sameEntry(a.item.entry, b.item.entry)
}

function sameProps(a: Props, b: Props): boolean {
  return a.hourHeight === b.hourHeight && a.columnPx === b.columnPx && a.tabbable === b.tabbable && a.selected === b.selected && a.store === b.store && a.register === b.register && sameBlock(a.block, b.block)
}

export const EntryBlock = memo(function EntryBlock({ block, hourHeight, columnPx, tabbable, selected, store, register }: Props) {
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
  const cascade = block.columns > MAX_SIDE_BY_SIDE
  const top = (block.startMinute / 60) * hourHeight
  const height = Math.max(MIN_BLOCK_PX, ((block.endMinute - block.startMinute) / 60) * hourHeight - 1)
  const compact = height < 36
  const roomy = height >= 52
  const lines = Math.max(1, Math.floor((height - 20) / 15))
  const narrow = !cascade && columnPx < 80
  const style = {
    top,
    height,
    left: cascade ? `calc(${block.column} * min(${CASCADE_STEP_PX}px, (100% - 48px) / ${block.columns - 1}))` : `${(block.column / block.columns) * 100}%`,
    width: cascade ? `calc(100% - ${block.column} * min(${CASCADE_STEP_PX}px, (100% - 48px) / ${block.columns - 1}) - 3px)` : `calc(${(block.span / block.columns) * 100}% - 3px)`,
    zIndex: cascade ? block.column + 1 : undefined,
  }
  const title = entry.title || t('plugin.calendar.untitled')
  const range = `${fmt.time(item.startMs)} – ${fmt.time(item.endMs)}`
  const bufferBefore = ((entry.bufferMinutes ?? 0) / 60) * hourHeight
  return (
    <Fragment>
      {bufferBefore > 0 && !block.continuesBefore ? (
        <div className={cn('absolute rounded-sm opacity-25', SIGNAL_BG[entry.color])} style={{ top: top - bufferBefore, height: bufferBefore, left: style.left, width: style.width }} aria-hidden="true" />
      ) : null}
      <div
        ref={(element) => register(item.key, element)}
        role="button"
        tabIndex={tabbable ? 0 : -1}
        className={cn(chipClass(entry, selected, dragging), 'group/ev touch-pan-y pr-1.5 pl-2.5 text-xs leading-4', compact ? 'flex items-center gap-1 py-0' : 'pt-0.5', narrow && 'pr-0.5 pl-2')}
        style={style}
        data-occ={item.key}
        aria-label={`${title}, ${range}${entry.detail ? `, ${entry.detail}` : ''}`}
        aria-pressed={selected}
        title={`${title}\n${range}`}
      >
        <SignalBar signal={entry.color} />
        {entry.editable && !block.continuesBefore ? <div className="absolute inset-x-0 top-0 z-1 h-1.5 cursor-ns-resize" data-handle="start" /> : null}
        <span className={cn('block truncate font-medium', roomy && 'whitespace-normal', compact && 'flex-none')} style={roomy ? { display: '-webkit-box', WebkitBoxOrient: 'vertical', WebkitLineClamp: lines } : undefined}>
          {title}
        </span>
        {narrow ? null : <span className={cn('block truncate text-muted-foreground', compact && 'min-w-0 flex-1')}>{compact ? fmt.time(item.startMs) : range}</span>}
        {roomy && !narrow && entry.detail ? <span className="block truncate text-muted-foreground">{entry.detail}</span> : null}
        {entry.editable && !block.continuesAfter ? (
          <div className="absolute inset-x-0 bottom-0 z-1 h-1.5 cursor-ns-resize" data-handle="end">
            <span className="absolute bottom-0.5 left-1/2 hidden h-0.5 w-4 -translate-x-1/2 rounded-sm bg-subtle group-hover/ev:block" />
          </div>
        ) : null}
      </div>
    </Fragment>
  )
}, sameProps)
