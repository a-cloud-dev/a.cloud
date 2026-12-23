import { cn } from './shadcn/utils'

const MOST_SHOWN = 99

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
