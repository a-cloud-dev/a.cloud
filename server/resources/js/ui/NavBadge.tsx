import type { ReactNode } from 'react'
import type { Locale } from '@/i18n'
import { cn } from './shadcn/utils'

const MOST_SHOWN = 99
const MOST_IN_FULL = 9999
const PILL = 'min-w-4 rounded-full px-1 text-center text-[10px] leading-4 font-semibold tabular-nums'
const STRONG = 'bg-primary text-primary-foreground'

const pillText = (count: number) => (count > MOST_SHOWN ? `${MOST_SHOWN}+` : count)
export const listCount = (count: number, locale: Locale): string => new Intl.NumberFormat(locale, count > MOST_IN_FULL ? { notation: 'compact' } : undefined).format(count)
export function NavBadge({ count, strong }: { count?: number | null; strong?: boolean }) {
  if (count) {
    return (
      <span aria-hidden data-wide={count > 9 || undefined} className={cn(PILL, 'absolute -top-1.5 left-3', strong ? STRONG : 'border border-border bg-muted text-muted-foreground')}>
        {pillText(count)}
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
    </span>
  )
}

export function CountBeside({ count, children }: { count: number; children: ReactNode }) {
  if (count === 0) return children
  return (
    <span className="inline-flex shrink-0 items-center">
      {children}
      <span aria-hidden className={cn(PILL, STRONG, 'pointer-events-none z-1 -ml-1 pointer-coarse:-ml-1.5')}>{pillText(count)}</span>
    </span>
  )
}
