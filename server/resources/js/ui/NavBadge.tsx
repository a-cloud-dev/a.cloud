import type { ReactNode } from 'react'
import type { Locale } from '@/i18n'
import { cn } from './shadcn/utils'

const MOST_SHOWN = 99
const MOST_IN_FULL = 9999

export const listCount = (count: number, locale: Locale): string => new Intl.NumberFormat(locale, count > MOST_IN_FULL ? { notation: 'compact' } : undefined).format(count)
export function NavBadge({ count, strong, inside = false }: { count?: number | null; strong?: boolean; inside?: boolean }) {
  if (count) {
    return (
      <span aria-hidden data-wide={count > 9 || undefined} className={cn('absolute min-w-4 rounded-full px-1 text-center text-[10px] leading-4 font-semibold tabular-nums', inside ? 'top-0.5 left-4 pointer-coarse:left-5' : '-top-1.5 left-3', strong ? 'bg-primary text-primary-foreground' : 'border border-border bg-muted text-muted-foreground')}>
        {count > MOST_SHOWN ? `${MOST_SHOWN}+` : count}
      </span>
    )
  }
  return strong ? <span aria-hidden data-slot="nav-dot" className="absolute -top-0.5 -right-0.5 size-2 rounded-full bg-primary" /> : null
}

export function Badged({ count, inside, children }: { count: number; inside?: boolean; children: ReactNode }) {
  return (
    <span className="relative inline-flex">
      {children}
      <NavBadge count={count} strong inside={inside} />
    </span>
  )
}
