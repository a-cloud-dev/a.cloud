import type { ComponentProps, ReactNode } from 'react'
import { cn } from '@/ui/cn'

type Props = ComponentProps<'svg'> & {
  label: string
  overlay?: ReactNode
}

export function CanvasViewport({ label, overlay, className, children, ...canvas }: Props) {
  return (
    <div className="relative flex min-h-0 min-w-0 flex-1 overflow-hidden bg-muted dark:bg-sidebar">
      <svg
        {...canvas}
        role="region"
        aria-label={label}
        tabIndex={0}
        className={cn('block h-full min-h-0 w-full flex-1 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring', className)}
      >
        {children}
      </svg>
      {overlay}
    </div>
  )
}
