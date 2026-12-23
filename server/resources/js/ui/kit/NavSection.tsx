import { use, type ReactNode } from 'react'
import { InStrip } from '../navStrip'

export function NavSection({ title, action, children }: { title?: string; action?: ReactNode; children: ReactNode }) {
  if (use(InStrip)) {
    return (
      <section aria-label={title} className="flex w-full flex-col items-center gap-1 border-border [&+&]:border-t [&+&]:pt-1">
        {children}
        {action}
      </section>
    )
  }
  return (
    <section className="flex flex-col gap-px">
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
