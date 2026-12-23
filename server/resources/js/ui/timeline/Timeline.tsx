import { useId, useReducer, type CSSProperties } from 'react'
import { Empty } from '../Empty'
import { useFocusRequest, useTimelineView } from '../hooks/useTimelineView'
import { useIsPhone } from '../hooks/useMediaQuery'
import { Away } from './Away'
import { Backdrop } from './Backdrop'
import { Header } from './Header'
import { joined } from './linkPaths'
import { Links } from './Links'
import { NameCell } from './NameCell'
import { visibleRows } from './rows'
import { DAY_WIDTH, rangeFor } from './time'
import { Track } from './Track'
import { HEAD, ROW, spanOf, type Draft, type Linking, type TimelineProps, type TimelineRow } from './types'
import { useGestures } from './useGestures'
import { useKeys } from './useKeys'

const COLUMN = 288
const PHONE_COLUMN = 160
const OVERSCAN = 6
const UNMEASURED = 30
const VIEWPORT = 1200

type State = { folds: ReadonlyMap<string, boolean>; draft: Draft | null; linking: Linking | null; active: string | null; request: string | null }

const sticky = (column: number): CSSProperties & Record<'--timeline-column', string> => ({ '--timeline-column': `${column + 8}px` })

const merge = (state: State, change: Partial<State>): State => ({ ...state, ...change })

const FRESH: State = { folds: new Map(), draft: null, linking: null, active: null, request: null }

export function Timeline({ label, column, scale, today, rows, links = [], markers = [], empty, format, texts, onMove, onOpen, onLink }: TimelineProps) {
  const [{ folds, draft, linking, active, request }, patch] = useReducer(merge, FRESH)
  const setDraft = (next: Draft | null) => patch({ draft: next })
  const setLinking = (next: Linking | null) => patch({ linking: next })
  const helpId = useId()
  const phone = useIsPhone()
  const columnWidth = phone ? PHONE_COLUMN : COLUMN
  const dayWidth = DAY_WIDTH[scale]
  const days = [...rows.flatMap((row) => [row.start, row.end].filter((day) => day !== undefined)), ...markers.map((marker) => marker.day)]
  const range = rangeFor(days, today, scale, VIEWPORT)
  const { ref, width: viewWidth, height: viewHeight, left, top, onScroll, showDay } = useTimelineView(range.from, dayWidth, today, columnWidth)

  const isOpen = (row: TimelineRow) => !(folds.get(row.id) ?? row.folded ?? false)
  const shown = draft ? rows.map((row) => (row.id === draft.id ? { ...row, ...draft.span } : row)) : rows
  const lines = visibleRows(shown, (row) => !isOpen(row))
  const byId = new Map(shown.map((row) => [row.id, row]))
  const spans = (id: string) => {
    const row = byId.get(id)
    return row ? spanOf(row) : null
  }
  const saved = (id: string) => {
    const row = rows.find((each) => each.id === id)
    return row ? spanOf(row) : null
  }
  const current = active !== null && lines.some((line) => line.row.id === active) ? active : (lines[0]?.row.id ?? null)
  const fold = (row: TimelineRow) => patch({ folds: new Map(folds).set(row.id, isOpen(row)) })
  const go = (id: string, part: 'name' | 'bar') => patch({ active: id, request: `${id}:${part}` })

  const gestures = useGestures({ lines, from: range.from, dayWidth, column: columnWidth, spans, draft, setDraft, linking, setLinking, onMove, onOpen, onLink })
  const keys = useKeys({ lines, today, draft, setDraft, linking, setLinking, isOpen, fold, go, spans, saved, onMove, onOpen, onLink })
  useFocusRequest(ref, request, () => patch({ request: null }))

  const width = (range.to - range.from) * dayWidth
  const height = lines.length * ROW
  const first = Math.max(0, Math.floor(top / ROW) - OVERSCAN)
  const last = Math.min(lines.length - 1, first + (viewHeight > 0 ? Math.ceil(viewHeight / ROW) + 2 * OVERSCAN : UNMEASURED))
  const places = lines.map((_, at) => at).filter((at) => (at >= first && at <= last) || lines[at]?.row.id === current)
  const across = Math.max(viewWidth, VIEWPORT) / dayWidth
  const window = {
    from: range.from,
    first: Math.max(range.from, Math.floor(range.from + left / dayWidth - across / 2)),
    last: Math.min(range.to, Math.ceil(range.from + left / dayWidth + across * 1.5)),
    width,
  }
  const seen = [left, left + (viewWidth || VIEWPORT) - columnWidth] as const
  const said = linking && linking.x === undefined ? texts.linking(byId.get(linking.from)?.title ?? '', byId.get(linking.to)?.title ?? '') : draft ? `${byId.get(draft.id)?.title ?? ''}: ${format.day(draft.span.start)} – ${format.day(draft.span.end)}` : ''

  return (
    <div className="grid min-w-0 grid-cols-[minmax(0,1fr)]">
      {rows.length === 0 ? <Empty layout="note" title={empty ?? label} /> : null}
      <div
        ref={ref}
        data-slot="timeline"
        role="treegrid"
        aria-label={label}
        aria-rowcount={lines.length}
        hidden={rows.length === 0}
        onScroll={onScroll}
        className="relative max-h-[70vh] overflow-auto overscroll-x-contain rounded-md border border-border bg-background select-none"
        style={sticky(columnWidth)}
      >
        <div className="relative" style={{ width: columnWidth + width, height: HEAD + height }}>
          <Header column={column} columnWidth={columnWidth} scale={scale} window={window} dayWidth={dayWidth} today={today} format={format} todayLabel={texts.today} onToday={() => showDay(today)} markers={markers} />
          <div data-slot="timeline-body" className="relative" style={{ height }} onPointerMove={gestures.move} onPointerUp={gestures.up} onPointerCancel={gestures.cancel}>
            <div className="absolute inset-y-0" style={{ left: columnWidth, width }}>
              <Backdrop scale={scale} from={range.from} first={window.first} last={window.last} dayWidth={dayWidth} today={today} markers={markers} />
              <Links links={joined(links, lines, shown, range.from, dayWidth, [first, last])} width={width} height={height} loose={gestures.loose} />
            </div>
            {places.map((at) => {
              const line = lines[at]
              if (!line) return null
              const { row } = line
              const span = spanOf(row)
              return (
                <div key={row.id} role="row" data-row={row.id} aria-level={line.depth + 1} aria-rowindex={at + 1} aria-expanded={line.parent ? isOpen(row) : undefined} className="group/row absolute flex hover:bg-muted/40" style={{ top: at * ROW, height: ROW, width: columnWidth + width }} onFocus={() => patch({ active: row.id })}>
                  <NameCell line={line} indent={phone ? 8 : 14} width={columnWidth} open={isOpen(row)} active={row.id === current} texts={texts} onFold={() => fold(row)} onOpen={onOpen ? () => onOpen(row.id) : undefined} onKey={(event) => keys.onName(event, line)} />
                  <div role="gridcell" className="relative shrink-0" style={{ width }}>
                    {span ? <Away span={span} from={range.from} dayWidth={dayWidth} seen={seen} label={texts.show(row.title)} onShow={() => showDay(span.start)} /> : null}
                    <Track
                      row={row}
                      span={span}
                      from={range.from}
                      dayWidth={dayWidth}
                      column={columnWidth}
                      active={row.id === current}
                      targeted={linking?.to === row.id && linking.from !== row.id}
                      draft={draft?.id === row.id}
                      drawing={draft?.id === row.id && draft.drawing === true}
                      format={format}
                      drawLabel={texts.draw(row.title)}
                      describedBy={helpId}
                      movable={onMove !== undefined}
                      linkable={onLink !== undefined}
                      onDown={(event, drag) => gestures.down(event, row.id, drag)}
                      onKey={(event) => keys.onBar(event, row.id)}
                      onCreate={() => keys.create(row.id)}
                      onOpen={onOpen ? () => onOpen(row.id) : undefined}
                      onBlur={() => {
                        if (request === null) keys.commit()
                      }}
                    />
                  </div>
                </div>
              )
            })}
          </div>
        </div>
      </div>
      <p id={helpId} className="sr-only">
        {texts.help}
      </p>
      <span aria-live="polite" className="sr-only">
        {said}
      </span>
    </div>
  )
}
