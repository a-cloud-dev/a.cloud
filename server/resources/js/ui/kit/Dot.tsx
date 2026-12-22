import type { ReactNode } from 'react'
import { SIGNAL_BG, SIGNAL_TEXT, type Signal } from '../theme/signal'
import { cn } from '../shadcn/utils'
import { CHIP } from './chip'

export function Dot({ signal, small }: { signal: Signal; small?: boolean }) {
  return <span aria-hidden="true" className={cn('shrink-0 rounded-full', small ? 'size-1.5' : 'size-2', SIGNAL_BG[signal])} />
}

export function SignalIcon({ signal, label, children }: { signal: Signal; label?: string; children: ReactNode }) {
  return (
    <span role={label ? 'img' : undefined} aria-label={label} className={cn('inline-flex shrink-0 items-center justify-center', SIGNAL_TEXT[signal])}>
      {children}
    </span>
  )
}

export function Tag({ children, signal, icon, strong }: { children: ReactNode; signal?: Signal; icon?: ReactNode; strong?: boolean }) {
  return (
    <span data-slot="tag" className={cn(CHIP, 'gap-1 px-1.5 whitespace-nowrap', strong ? 'bg-accent text-foreground' : 'bg-muted text-muted-foreground', '[&_svg]:size-3')}>
      {signal ? <Dot signal={signal} small /> : null}
      {icon}
      {children}
    </span>
  )
}
