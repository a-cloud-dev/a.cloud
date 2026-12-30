import type { ReactNode } from 'react'
import { AVATAR_BG, SIGNAL_TEXT, type Signal } from '../theme/signal'
import { ENTRY_GROUND } from '../theme/entryFill'
import { cn } from '../shadcn/utils'
import { CHIP } from './chip'

export function Dot({ signal, small }: { signal: Signal; small?: boolean }) {
  return <span aria-hidden="true" className={cn('shrink-0 rounded-full', small ? 'size-1.5' : 'size-2', ENTRY_GROUND[signal])} />
}

export function SignalIcon({ signal, label, children }: { signal: Signal; label?: string; children: ReactNode }) {
  return (
    <span role={label ? 'img' : undefined} aria-label={label} className={cn('inline-flex shrink-0 items-center justify-center', SIGNAL_TEXT[signal])}>
      {children}
    </span>
  )
}

export function Tag({ children, signal, icon, strong, filled, cut }: { children: ReactNode; signal?: Signal; icon?: ReactNode; strong?: boolean; filled?: boolean; cut?: string }) {
  const plain = strong ? 'bg-accent text-foreground' : 'bg-muted text-muted-foreground'
  return (
    <span data-slot="tag" className={cn(CHIP, 'gap-1 px-1.5 whitespace-nowrap', filled ? AVATAR_BG[signal ?? 'gray'] : plain, cut && 'max-w-full shrink', '[&_svg]:size-3')}>
      {signal && !filled ? <Dot signal={signal} small /> : null}
      {icon}
      {cut ? <span title={cut} className="truncate">{children}</span> : children}
    </span>
  )
}
