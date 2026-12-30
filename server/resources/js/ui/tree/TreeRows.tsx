import { Fragment, type ReactNode } from 'react'
import type { TreeRow } from './model'
import type { Sight } from './useRowsInSight'

const GAP = 1

type Props = { sight: Sight; rows: readonly TreeRow[]; kept: readonly (string | null | undefined)[]; children: (row: TreeRow) => ReactNode }

const Space = ({ rows, step }: { rows: number; step: number }) => (rows > 0 ? <div role="presentation" className="shrink-0" style={{ height: rows * step - GAP }} /> : null)

export function TreeRows({ sight, rows, kept, children }: Props) {
  const { from, to, step } = sight
  const keys = new Set(kept)
  const drawn = rows.flatMap((row, at) => ((at >= from && at < to) || keys.has(row.node.key) ? [{ row, at }] : []))
  return (
    <>
      {drawn.map(({ row, at }, place) => (
        <Fragment key={row.node.key}>
          <Space rows={at - (drawn[place - 1]?.at ?? -1) - 1} step={step} />
          {children(row)}
        </Fragment>
      ))}
      <Space rows={rows.length - (drawn.at(-1)?.at ?? -1) - 1} step={step} />
    </>
  )
}
