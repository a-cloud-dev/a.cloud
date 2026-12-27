import type { ReactNode } from 'react'
import { Sheet, SheetContent, SheetTitle } from './shadcn/sheet'
import { cn } from './shadcn/utils'

type Props = { open: boolean; onClose: () => void; title: string; side?: 'left' | 'right' | 'bottom'; className?: string; children: ReactNode }

const ROUNDED = { left: 'rounded-r-lg', right: 'rounded-l-lg', bottom: 'rounded-t-lg' }

export function Drawer({ open, onClose, title, side = 'left', className, children }: Props) {
  return (
    <Sheet open={open} onOpenChange={(next) => (next ? undefined : onClose())}>
      <SheetContent side={side} aria-describedby={undefined} className={cn('gap-2 overflow-y-auto p-2 pb-4', ROUNDED[side], className)}>
        <SheetTitle className="sr-only">{title}</SheetTitle>
        {children}
      </SheetContent>
    </Sheet>
  )
}
