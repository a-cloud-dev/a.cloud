import type { ReactNode } from 'react'
import { cn } from '@/ui/cn'

export function PropertySection({ title, actions, children }: { title: string; actions?: ReactNode; children: ReactNode }) {
  return (
    <section aria-label={title} className="grid gap-3 border-b border-border px-4 py-3 last:border-b-0">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-xs font-semibold text-foreground">{title}</h3>
        {actions}
      </div>
      {children}
    </section>
  )
}

export function PropertyField({ label, children, wide = false }: { label: string; children: ReactNode; wide?: boolean }) {
  return (
    <div className={cn('grid min-w-0 grid-cols-1 gap-1', wide && 'col-span-2')}>
      <span className="truncate text-xs text-muted-foreground" aria-hidden>{label}</span>
      {children}
    </div>
  )
}
