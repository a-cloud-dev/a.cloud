import { Link } from '@inertiajs/react'
import type { ReactNode } from 'react'

export type BottomItem = { href: string; icon: ReactNode; label: string; active: boolean; count?: number }

export function BottomNav({ items, label }: { items: readonly BottomItem[]; label: string }) {
  return (
    <nav aria-label={label} data-tw className="flex h-16 shrink-0 border-t border-border bg-sidebar pb-safe-bottom">
      {items.map((item) => (
        <Link
          key={item.href}
          href={item.href}
          aria-current={item.active ? 'page' : undefined}
          className="flex min-w-0 flex-1 flex-col items-center justify-center gap-1 text-xs text-muted-foreground no-underline outline-none aria-[current=page]:font-medium aria-[current=page]:text-foreground"
        >
          <span className="relative inline-flex">
            {item.icon}
            {item.count ? <span className="absolute -top-1 -right-3 min-w-4 rounded-sm bg-primary px-1 text-center text-xs font-medium text-primary-foreground tabular-nums">{item.count > 99 ? '99+' : item.count}</span> : null}
          </span>
          <span className="truncate">{item.label}</span>
        </Link>
      ))}
    </nav>
  )
}
