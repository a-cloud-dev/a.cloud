import { useState } from 'react'
import { useGridKeys } from '../hooks/useGridKeys'
import { cn } from '../shadcn/utils'

type Props = { rows?: number; columns?: number; caption: (rows: number, columns: number) => string; onPick: (rows: number, columns: number) => void; onHighlight?: (size: { rows: number; columns: number } | null) => void }

export function GridPicker({ rows = 8, columns = 10, caption, onPick, onHighlight }: Props) {
  const [hover, setHover] = useState<{ row: number; column: number }>({ row: 0, column: 0 })
  const keys = useGridKeys(columns)
  const set = (row: number, column: number) => {
    setHover({ row, column })
    onHighlight?.(row === 0 ? null : { rows: row, columns: column })
  }
  return (
    <div className="grid gap-2" onMouseLeave={() => set(0, 0)}>
      <div role="grid" onKeyDown={keys} aria-label={caption(hover.row || 1, hover.column || 1)} className="grid gap-0.5" style={{ gridTemplateColumns: `repeat(${columns}, 1.125rem)` }}>
        {Array.from({ length: rows * columns }, (_, index) => {
          const row = Math.floor(index / columns) + 1
          const column = (index % columns) + 1
          const active = row <= hover.row && column <= hover.column
          return (
            <button
              key={index}
              type="button"
              role="gridcell"
              aria-label={caption(row, column)}
              onMouseEnter={() => set(row, column)}
              onFocus={() => set(row, column)}
              onClick={() => onPick(row, column)}
              className={cn('size-4.5 cursor-pointer rounded-xs border outline-none', active ? 'border-primary bg-accent' : 'border-border')}
            />
          )
        })}
      </div>
      <p className="min-h-5 text-center text-sm text-muted-foreground">{hover.row > 0 ? caption(hover.row, hover.column) : ''}</p>
    </div>
  )
}
