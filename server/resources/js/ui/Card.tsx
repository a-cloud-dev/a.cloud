import type { ReactNode } from 'react'
import { cn } from './shadcn/utils'

type Props = { title?: string; description?: string; actions?: ReactNode; children?: ReactNode; label?: string; flush?: boolean; footer?: ReactNode; className?: string }

export function Card({ title, description, actions, children, label, flush = false, footer, className }: Props) {
  return (
    <section data-slot="card" aria-label={label ?? title} className={cn('min-w-0 rounded-md border border-border bg-background', className)}>
      {title || actions ? (
        <header className="flex min-h-toolbar flex-wrap items-center gap-x-3 gap-y-2 px-4 pt-3">
          <div className="min-w-48 flex-1">
            {title ? <h2 className="text-base font-semibold">{title}</h2> : null}
            {description ? <p className="text-sm text-muted-foreground">{description}</p> : null}
          </div>
          {actions}
        </header>
      ) : null}
      {children ? <div className={cn('min-w-0', flush ? 'overflow-hidden rounded-md' : 'grid gap-3 p-4', (title || actions) && 'pt-3')}>{children}</div> : null}
      {footer ? <footer className="flex min-h-toolbar items-center justify-end gap-2 border-t border-border px-3">{footer}</footer> : null}
    </section>
  )
}
