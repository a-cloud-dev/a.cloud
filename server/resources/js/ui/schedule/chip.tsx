import { CheckIcon } from 'lucide-react'
import { cn } from '../cn'
import { Icon, type LucideIcon } from '../Icon'
import { ENTRY_FILL, ENTRY_HATCH, ENTRY_LINE, ENTRY_PAST } from '../theme/entryFill'
import { SIGNAL_BG, type Signal } from '../theme/signal'
import type { Item } from './items'

export function lookOf({ entry, isPast }: Pick<Item, 'entry' | 'isPast'>): string {
  const line = ENTRY_LINE[entry.color]
  if (entry.declined) return cn(line, 'text-muted-foreground line-through')
  if (entry.state === 'unanswered' || entry.state === 'free') return cn(line, isPast && 'text-muted-foreground')
  if (entry.state === 'tentative') return cn(line, ENTRY_HATCH[entry.color])
  return isPast ? ENTRY_PAST[entry.color] : ENTRY_FILL[entry.color]
}

export function chipClass(item: Item, selected: boolean, dragging = false): string {
  return cn(
    '@container/entry absolute box-border cursor-pointer overflow-hidden rounded-sm ring-1 ring-background outline-none hover:brightness-95 focus-visible:z-3 focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-1 focus-visible:ring-offset-background',
    lookOf(item),
    selected && 'z-3 shadow-md ring-2 ring-primary ring-offset-1 ring-offset-background',
    dragging && 'opacity-40',
  )
}

export function AlsoBars({ signals }: { signals: readonly Signal[] | undefined }) {
  if (!signals || signals.length === 0) return null
  return (
    <span aria-hidden="true" data-slot="also" className="absolute inset-y-0 right-0 flex w-1 flex-col gap-px bg-background">
      {signals.map((signal) => <span key={signal} className={cn('flex-1', SIGNAL_BG[signal])} />)}
    </span>
  )
}

export function CheckMark({ check, className }: { check: 'open' | 'done'; className?: string }) {
  return (
    <span data-check={check} aria-hidden="true" className={cn('relative z-1 mr-1 inline-flex size-3 flex-none cursor-pointer items-center justify-center rounded-full border border-current align-middle after:absolute after:-inset-1.5 hover:bg-current/20', className)}>
      {check === 'done' ? <CheckIcon className="size-2" strokeWidth={4} /> : null}
    </span>
  )
}

export function EntryIcon({ icon, className = 'size-3 @max-[5rem]/entry:hidden' }: { icon: LucideIcon | undefined; className?: string }) {
  return icon ? <Icon icon={icon} className={cn('mr-1 inline-block align-[-0.15em]', className)} /> : null
}
