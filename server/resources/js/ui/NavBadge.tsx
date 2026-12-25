import type { ReactNode } from 'react'
import { cn } from './shadcn/utils'

const MOST_SHOWN = 99
const MOST_IN_FULL = 9999
const short = new Intl.NumberFormat('en', { notation: 'compact' })

export const listCount = (count: number): string => (count > MOST_IN_FULL ? short.format(count) : String(count))

export function NavBadge({ count, strong }: { count?: number | null; strong?: boolean }) {
  if (count) {
    return (
      <span aria-hidden className={cn('absolute -top-1.5 left-3 min-w-4 rounded-full px-1 text-center text-[10px] leading-4 font-semibold tabular-nums', strong ? 'bg-primary text-primary-foreground' : 'border border-border bg-muted text-muted-foreground')}>
        {count > MOST_SHOWN ? `${MOST_SHOWN}+` : count}
      </span>
    )
  }
  return strong ? <span aria-hidden data-slot="nav-dot" className="absolute -top-0.5 -right-0.5 size-2 rounded-full bg-primary" /> : null
}

export function Badged({ count, children }: { count: number; children: ReactNode }) {
  return (
    <span className="relative inline-flex">
      {children}
      <NavBadge count={count} strong />
      <span className="sr-only">{count}</span>
    </span>
  )
}
