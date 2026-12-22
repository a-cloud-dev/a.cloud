import { cn } from '../shadcn/utils'
import { Table, TableBody, TableCell, TableHead, TableRow } from '../Table'
import { paintBackground } from './contrast'
import type { BlockEnv } from './env'
import type { RichLength, RichTable } from './types'
import { BlockList } from './BlockList'

const MAX_COLUMNS = 64
const MAX_ROWS = 200

function size(length: RichLength | null | undefined): string | undefined {
  return length ? `${length.value}${length.percent ? '%' : 'px'}` : undefined
}

export function TableView({ table, env }: { table: RichTable; env: BlockEnv }) {
  const paint = paintBackground(table.background, env.background, env.theme)
  const inner: BlockEnv = { ...env, background: paint.background }
  return (
    <div className="max-w-full overflow-x-auto print:overflow-visible">
      <Table className={cn('w-auto max-w-full border-collapse', table.border && 'border border-border')} style={{ width: size(table.width), backgroundColor: paint.css }}>
        <TableBody>
          {table.rows.map((row, rowIndex) => (
            <TableRow key={rowIndex} className="border-0 hover:bg-transparent">
              {row.map((cell, cellIndex) => {
                const cellPaint = paintBackground(cell.background, paint.background, env.theme)
                const Cell = cell.header ? TableHead : TableCell
                return (
                  <Cell
                    key={cellIndex}
                    colSpan={Math.min(cell.colspan ?? 1, MAX_COLUMNS)}
                    rowSpan={Math.min(cell.rowspan ?? 1, MAX_ROWS)}
                    className={cn('h-auto align-top text-left whitespace-normal', table.layout || (cell.padding ?? null) !== null ? 'p-0' : 'px-2 py-1', table.border && 'border border-border', cell.header && 'font-semibold')}
                    style={{ width: size(cell.width), backgroundColor: cellPaint.css, padding: cell.padding ?? undefined }}
                  >
                    <BlockList blocks={cell.blocks} env={{ ...inner, background: cellPaint.background }} />
                  </Cell>
                )
              })}
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  )
}
