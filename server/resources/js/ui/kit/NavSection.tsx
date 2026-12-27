import { use, type ReactNode } from 'react'
import { InStrip } from '../navStrip'
import { cn } from '../shadcn/utils'

export function NavSection({ title, action, children }: { title?: string; action?: ReactNode; children: ReactNode }) {
  if (use(InStrip)) {
    return (
      <section aria-label={title} className="flex w-full flex-col items-center gap-1 border-border empty:hidden [section:not(:empty)+&]:border-t [section:not(:empty)+&]:pt-1">
        {children}
        {action}
      </section>
    )
  }
  return (
    <section className={cn('flex flex-col gap-px', !title && '[section+&]:mt-2')}>
      {title ? (
        <div className="mt-3 mb-0.5 flex h-dense items-center pr-0.5 pl-2">
          <h2 className="flex-1 truncate text-xs font-medium text-subtle">{title}</h2>
          {action}
        </div>
      ) : null}
      {children}
    </section>
  )
}
