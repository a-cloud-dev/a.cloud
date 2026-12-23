import type { ReactNode } from 'react'

export const noop = () => undefined

export function Group({ title, children }: { title: string; children: ReactNode }) {
  const id = `group-${title.toLowerCase().replaceAll(' ', '-')}`
  return (
    <section aria-labelledby={id} data-group={title} className="grid gap-4">
      <h1 id={id} className="text-xl font-semibold tracking-tight">{title}</h1>
      <div className="gap-4 md:columns-2 xl:columns-3">{children}</div>
    </section>
  )
}

export function Cell({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title} data-demo={title} className="mb-4 flex break-inside-avoid flex-col overflow-hidden rounded-lg border border-border bg-card">
      <h2 className="border-b border-border bg-sidebar px-4 py-2 text-xs font-medium text-muted-foreground">{title}</h2>
      <div className="grid min-w-0 justify-items-start gap-3 p-4">{children}</div>
    </section>
  )
}

export function Wide({ children }: { children: ReactNode }) {
  return <div className="w-full min-w-0">{children}</div>
}

export function Row({ children }: { children: ReactNode }) {
  return <div className="flex flex-wrap items-center gap-2">{children}</div>
}
