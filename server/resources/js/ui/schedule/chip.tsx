import { cn } from '../cn'
import { SIGNAL_BG, type Signal } from '../theme/signal'
import type { ScheduleEntry } from './types'

export function chipClass(entry: ScheduleEntry, selected: boolean, dragging = false): string {
  return cn(
    'absolute box-border cursor-pointer overflow-hidden rounded-sm bg-muted text-foreground outline-none hover:z-9 hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/60',
    entry.state === 'free' && 'border border-border bg-background',
    entry.state === 'tentative' && 'border border-dashed border-input bg-background',
    entry.declined && 'text-muted-foreground line-through opacity-60',
    selected && 'z-3 ring-2 ring-primary',
    dragging && 'opacity-40',
  )
}

export function SignalBar({ signal }: { signal: Signal }) {
  return <span aria-hidden="true" className={cn('absolute inset-y-0 left-0 w-1 rounded-l-sm', SIGNAL_BG[signal])} />
}
