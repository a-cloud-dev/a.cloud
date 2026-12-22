import { useState } from 'react'
import type { TextEngine } from '../engine/TextEngine'
import { PX_PER_PT } from '../schema/units'
import { DragStrip } from './DragStrip'
import type { TableLayout } from './layout'
import { setRowHeight, setWidths, tableAt } from './tableOps'

const MIN_WIDTH_PT = 24
const MIN_HEIGHT_PT = 12
const GRAB = 8

type Props = { engine: TextEngine; layout: TableLayout; label: (key: 'column' | 'row') => string }

function currentWidths(engine: TextEngine, count: number, layout: TableLayout): number[] {
  const attr = tableAt(engine.getState())?.node.attrs.widths
  const widths = Array.isArray(attr) ? attr.filter((value): value is number => typeof value === 'number') : []
  return widths.length === count ? widths : layout.columns.map((column) => column.width / PX_PER_PT)
}

function resized(snapshot: readonly number[], index: number, deltaPt: number): number[] {
  const next = [...snapshot]
  const left = snapshot[index] ?? MIN_WIDTH_PT
  const right = snapshot[index + 1]
  const grown = Math.max(MIN_WIDTH_PT, left + deltaPt)
  next[index] = grown
  if (right !== undefined) next[index + 1] = Math.max(MIN_WIDTH_PT, right - (grown - left))
  return next.map((value) => Math.round(value * 10) / 10)
}

export function ResizeHandles({ engine, layout, label }: Props) {
  const [snapshot, setSnapshot] = useState<number[]>([])
  const toPt = (delta: number) => delta / PX_PER_PT
  return (
    <>
      {layout.columns.map((column, index) => (
        <DragStrip
          key={`c${index}`}
          axis="x"
          cursor="col-resize"
          label={label('column')}
          className="hover:bg-primary/50"
          style={{ left: column.x + column.width - GRAB / 2, top: layout.top, width: GRAB, height: layout.height }}
          onStart={() => setSnapshot(currentWidths(engine, layout.columns.length, layout))}
          onMove={(delta) => void engine.exec(setWidths(resized(snapshot, index, toPt(delta))))}
          onEnd={(delta) => {
            void engine.exec(setWidths(snapshot))
            void engine.exec(setWidths(resized(snapshot, index, toPt(delta)), true))
          }}
        />
      ))}
      {layout.rows.map((row, index) => (
        <DragStrip
          key={`r${index}`}
          axis="y"
          cursor="row-resize"
          label={label('row')}
          className="hover:bg-primary/50"
          style={{ left: layout.left, top: row.y + row.height - GRAB / 2, width: layout.width, height: GRAB }}
          onMove={(delta) => void engine.exec(setRowHeight(index, row.height / PX_PER_PT + toPt(delta)))}
          onEnd={(delta) => void engine.exec(setRowHeight(index, Math.max(MIN_HEIGHT_PT, row.height / PX_PER_PT + toPt(delta))))}
        />
      ))}
    </>
  )
}
