import { useState, type ReactNode } from 'react'
import { useStoredValue, writeStored } from './hooks/useStoredValue'
import { ExpandButton } from './StateButtons'
import { cn } from './shadcn/utils'

const FOLDED = 'folded'

type Props = { title: string; hint?: string; facts?: ReactNode; actions?: ReactNode; children: ReactNode; framed?: boolean; collapsible?: boolean; divided?: boolean; className?: string; remember?: string }

export function Section({ title, hint, facts, actions, children, framed = false, collapsible = false, divided = false, className, remember }: Props) {
  const [unfolded, setUnfolded] = useState(true)
  const kept = useStoredValue(remember ?? '', '')
  const open = remember ? kept !== FOLDED : unfolded
  const toggle = () => (remember ? writeStored(remember, open ? FOLDED : '') : setUnfolded(!open))
  return (
    <section data-slot="section" aria-label={title} className={cn('grid min-w-0 content-start gap-2', framed && 'gap-3 rounded-md border border-border bg-card p-4', divided && 'gap-1 not-last:mb-6', className)}>
      <header className={cn('flex min-h-control flex-wrap items-center gap-2', divided && 'border-b border-border')}>
        {collapsible || remember ? <ExpandButton open={open} label={title} onClick={toggle} /> : null}
        <div className="min-w-0 grow basis-40">
          <h2 className={cn('truncate text-sm', divided ? 'font-medium text-muted-foreground' : 'font-semibold')}>{title}</h2>
          {hint ? <p className="text-sm text-muted-foreground">{hint}</p> : null}
        </div>
        {(facts || actions) && open ? (
          <div data-slot="section-beside" className="ml-auto flex max-w-full min-w-0 flex-wrap items-center justify-end gap-x-3 gap-y-1">
            {facts}
            {actions ? <div className="flex shrink-0 items-center gap-2">{actions}</div> : null}
          </div>
        ) : null}
      </header>
      {open ? children : null}
    </section>
  )
}
