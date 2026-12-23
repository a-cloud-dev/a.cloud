import type { ReactNode } from 'react'
import { cn } from './shadcn/utils'

export type Gap = 0 | 1 | 2 | 3 | 4 | 6

const GAP: Record<Gap, string> = { 0: 'gap-0', 1: 'gap-1', 2: 'gap-2', 3: 'gap-3', 4: 'gap-4', 6: 'gap-6' }

const COLUMNS = { 1: 'grid-cols-1', 2: 'grid-cols-1 @2xl:grid-cols-2', 3: 'grid-cols-1 @2xl:grid-cols-2 @4xl:grid-cols-3' }

type StackProps = { children: ReactNode; gap?: Gap; columns?: 1 | 2 | 3; aside?: ReactNode }

export function Stack({ children, gap = 2, columns, aside }: StackProps) {
  if (aside !== undefined) {
    return (
      <div data-slot="stack" className="@container w-full min-w-0">
        <div className={cn('grid grid-cols-1 items-start @2xl:grid-cols-[minmax(0,1fr)_minmax(0,18rem)]', GAP[gap])}>
          <div className={cn('flex min-w-0 flex-col [&>button]:self-start', GAP[gap])}>{children}</div>
          <aside className="min-w-0">{aside}</aside>
        </div>
      </div>
    )
  }
  if (columns !== undefined) {
    return (
      <div data-slot="stack" className="@container w-full min-w-0">
        <div className={cn('grid items-start', COLUMNS[columns], GAP[gap])}>{children}</div>
      </div>
    )
  }
  return (
    <div data-slot="stack" className={cn('flex w-full min-w-0 flex-col items-stretch [&>button]:self-start', GAP[gap])}>
      {children}
    </div>
  )
}

const ALIGN = { start: 'justify-start', end: 'justify-end', between: 'justify-between' }

type RowProps = { children: ReactNode; gap?: Gap; align?: keyof typeof ALIGN; wrap?: boolean }

export function Row({ children, gap = 2, align = 'start', wrap = false }: RowProps) {
  return (
    <div data-slot="row" className={cn('flex min-w-0 items-center', align !== 'start' && 'w-full', ALIGN[align], GAP[gap], wrap && 'flex-wrap')}>
      {children}
    </div>
  )
}

export function Spacer() {
  return <span aria-hidden="true" data-slot="spacer" className="min-w-0 flex-1" />
}
