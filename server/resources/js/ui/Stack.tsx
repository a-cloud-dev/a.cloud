import type { ReactNode, Ref } from 'react'
import { LINES_TOUCH } from './lineField'
import { cn } from './shadcn/utils'

type Gap = 0 | 1 | 2 | 3 | 4 | 6

const GAP: Record<Gap, string> = { 0: 'gap-0', 1: 'gap-1', 2: 'gap-2', 3: 'gap-3', 4: 'gap-4', 6: 'gap-6' }

export const formClass = cn('flex w-full max-w-xl flex-col items-start gap-3', LINES_TOUCH)

const COLUMN_EDGE = '[&>[data-edge=text]]:-ml-3 [&>[data-edge=compact]]:-ml-2 [&>[data-edge=icon]]:-ml-[7px] [&>[data-edge=small-icon]]:-ml-1.5'
const LINE_EDGE = '[&>[data-edge=text]:first-child]:-ml-3 [&>[data-edge=compact]:first-child]:-ml-2 [&>[data-edge=icon]:first-child]:-ml-[7px] [&>[data-edge=small-icon]:first-child]:-ml-1.5'

const COLUMNS = { 1: 'grid-cols-1', 2: 'grid-cols-1 @2xl:grid-cols-2', 3: 'grid-cols-1 @2xl:grid-cols-2 @4xl:grid-cols-3' }

type StackProps = { place?: string; children: ReactNode; gap?: Gap; columns?: 1 | 2 | 3; aside?: ReactNode }

export function Stack({ children, gap = 2, columns, aside, place }: StackProps) {
  if (aside !== undefined) {
    return (
      <div data-slot="stack" data-place={place} className="@container w-full min-w-0">
        <div className={cn('grid grid-cols-1 items-start @2xl:grid-cols-[minmax(0,1fr)_minmax(0,18rem)]', GAP[gap])}>
          <div className={cn('flex min-w-0 flex-col [&>button]:self-start', COLUMN_EDGE, GAP[gap])}>{children}</div>
          <aside className="min-w-0">{aside}</aside>
        </div>
      </div>
    )
  }
  if (columns !== undefined) {
    return (
      <div data-slot="stack" data-place={place} className="@container w-full min-w-0">
        <div className={cn('grid items-start', COLUMNS[columns], GAP[gap])}>{children}</div>
      </div>
    )
  }
  return (
    <div data-slot="stack" data-place={place} className={cn('flex w-full min-w-0 flex-col items-stretch [&>button]:self-start', COLUMN_EDGE, GAP[gap], LINES_TOUCH)}>
      {children}
    </div>
  )
}

const FIELDS_SHARE = '[&>[data-slot=people-field]]:flex-1 [&>[data-slot=field]]:min-w-0 [&>[data-slot=field]:not([data-fit])]:flex-1 [&>[data-slot=field]:has([data-date])]:grow-[1.5] [&>[data-slot=field]:has([data-date])]:min-w-36 pointer-coarse:[&>[data-slot=field]:has([data-date])]:min-w-40 [&>:has(>[data-slot=field])]:min-w-0 [&>:has(>[data-slot=field])]:flex-1 has-[>[data-slot=field]]:[&>button]:self-end has-[>*>[data-slot=field]]:[&>button]:self-end'

const BUTTONS_ON_THE_LINE = 'has-[>[data-line]]:[&>button]:mt-1 has-[>[data-line]]:[&>button]:self-start!'

const FIELDS_ON_TOP = 'has-[>[data-slot=people-field]]:items-start has-[>[data-slot=field]]:items-start has-[>*>[data-slot=field]]:items-start'

const CROSS = { start: 'items-start', center: 'items-center', end: 'items-end' }

const ALIGN = { start: 'justify-start', end: 'justify-end', between: 'justify-between' }

const STAYS = 'sticky top-0 z-10 w-full border-b border-border bg-background py-1 in-data-[slot=dialog-content]:bg-popover [&>button]:shrink-0 pointer-coarse:[&_button]:min-h-11 pointer-coarse:[&_button]:min-w-11'

type RowProps = { children: ReactNode; gap?: Gap; align?: keyof typeof ALIGN; cross?: keyof typeof CROSS; wrap?: boolean; stays?: boolean; ref?: Ref<HTMLDivElement> }

export function Row({ children, gap = 2, align = 'start', cross, wrap = false, stays = false, ref }: RowProps) {
  return (
    <div ref={ref} data-slot="row" className={cn('flex min-w-0', cross ? CROSS[cross] : cn('items-center', FIELDS_ON_TOP), FIELDS_SHARE, BUTTONS_ON_THE_LINE, align === 'end' ? undefined : LINE_EDGE, align !== 'start' && 'w-full', ALIGN[align], GAP[gap], wrap && 'flex-wrap', stays && STAYS)}>
      {children}
    </div>
  )
}

export function Spacer() {
  return <span aria-hidden="true" data-slot="spacer" className="min-w-0 flex-1" />
}
