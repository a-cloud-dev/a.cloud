import type { ReactNode } from 'react'
import { cn } from './shadcn/utils'

const TONE = { muted: 'text-muted-foreground', subtle: 'text-subtle', danger: 'text-destructive' }
const SIZE = { small: 'text-xs', normal: 'text-sm', large: 'text-lg font-semibold' }

type Props = { children: ReactNode; tone?: keyof typeof TONE; size?: keyof typeof SIZE; struck?: boolean; truncate?: boolean }

export function Text({ children, tone, size = 'normal', struck = false, truncate = false }: Props) {
  return (
    <span data-slot="text" className={cn('min-w-0', truncate ? 'truncate' : 'wrap-anywhere', SIZE[size], tone ? TONE[tone] : undefined, struck && 'text-muted-foreground line-through')}>
      {children}
    </span>
  )
}
