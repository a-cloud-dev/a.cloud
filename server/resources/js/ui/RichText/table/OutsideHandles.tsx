import { PlusIcon } from 'lucide-react'
import { Icon } from '../../Icon'
import { ToolbarButton } from '../../kit'
import { useLabels } from '../labels'
import type { TextEngine } from '../engine/TextEngine'
import { DragStrip } from './DragStrip'
import type { TableLayout } from './layout'
import { insertColumnAt, insertRowAt, moveColumn, moveRow, selectColumn, selectRow } from './tableOps'

const GRIP = 8
const OFFSET = 14
const GRIP_CLASS = 'rounded-sm bg-accent hover:bg-selected'

type Span = { start: number; size: number }

function nearest(spans: readonly Span[], center: number): number {
  let best = 0
  spans.forEach((span, index) => {
    const here = Math.abs(span.start + span.size / 2 - center)
    const there = Math.abs((spans[best]?.start ?? 0) + (spans[best]?.size ?? 0) / 2 - center)
    if (here < there) best = index
  })
  return best
}

function Plus({ x, y, label, onPress }: { x: number; y: number; label: string; onPress: () => void }) {
  return (
    <div className="absolute z-2 grid size-6 place-items-center rounded-md bg-primary text-primary-foreground opacity-0 transition-opacity hover:opacity-100 focus-within:opacity-100" style={{ left: x - 12, top: y - 12 }}>
      <ToolbarButton icon={<Icon icon={PlusIcon} size={16} />} label={label} onClick={onPress} className="h-6 min-w-6 text-primary-foreground hover:bg-transparent hover:text-primary-foreground" />
    </div>
  )
}

type Props = { engine: TextEngine; layout: TableLayout }

export function OutsideHandles({ engine, layout }: Props) {
  const t = useLabels()
  const columns: Span[] = layout.columns.map((column) => ({ start: column.x, size: column.width }))
  const rows: Span[] = layout.rows.map((row) => ({ start: row.y, size: row.height }))
  return (
    <>
      {columns.map((column, index) => (
        <DragStrip
          key={`gc${index}`}
          axis="x"
          cursor={layout.canReorder ? 'grab' : 'pointer'}
          label={t('table.column', { n: index + 1 })}
          className={GRIP_CLASS}
          style={{ left: column.start, top: layout.top - OFFSET, width: column.size, height: GRIP }}
          onClick={() => void engine.exec(selectColumn(index))}
          onEnd={(delta) => {
            if (!layout.canReorder) return
            const target = nearest(columns, column.start + column.size / 2 + delta)
            if (target !== index) void engine.exec(moveColumn(index, target))
          }}
        >
          {(delta) =>
            delta === null || !layout.canReorder ? null : (
              <div className="absolute top-0 w-0.75 bg-primary" style={{ left: (columns[nearest(columns, column.start + column.size / 2 + delta)]?.start ?? 0) - column.start, height: layout.height + OFFSET }} />
            )
          }
        </DragStrip>
      ))}
      {rows.map((row, index) => (
        <DragStrip
          key={`gr${index}`}
          axis="y"
          cursor={layout.canReorder ? 'grab' : 'pointer'}
          label={t('table.row', { n: index + 1 })}
          className={GRIP_CLASS}
          style={{ left: layout.left - OFFSET, top: row.start, width: GRIP, height: row.size }}
          onClick={() => void engine.exec(selectRow(index))}
          onEnd={(delta) => {
            if (!layout.canReorder) return
            const target = nearest(rows, row.start + row.size / 2 + delta)
            if (target !== index) void engine.exec(moveRow(index, target))
          }}
        >
          {(delta) =>
            delta === null || !layout.canReorder ? null : (
              <div className="absolute left-0 h-0.75 bg-primary" style={{ top: (rows[nearest(rows, row.start + row.size / 2 + delta)]?.start ?? 0) - row.start, width: layout.width + OFFSET }} />
            )
          }
        </DragStrip>
      ))}
      {Array.from({ length: columns.length + 1 }, (_, boundary) => {
        const x = boundary === 0 ? (columns[0]?.start ?? layout.left) : (columns[boundary - 1]?.start ?? 0) + (columns[boundary - 1]?.size ?? 0)
        return <Plus key={`pc${boundary}`} x={x} y={layout.top - OFFSET - 14} label={t('table.insertColumn')} onPress={() => void engine.exec(insertColumnAt(boundary))} />
      })}
      {Array.from({ length: rows.length + 1 }, (_, boundary) => {
        const y = boundary === 0 ? (rows[0]?.start ?? layout.top) : (rows[boundary - 1]?.start ?? 0) + (rows[boundary - 1]?.size ?? 0)
        return <Plus key={`pr${boundary}`} x={layout.left - OFFSET - 14} y={y} label={t('table.insertRow')} onPress={() => void engine.exec(insertRowAt(boundary))} />
      })}
    </>
  )
}
