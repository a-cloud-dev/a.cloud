import type { ReactNode } from 'react'
import { Sheet, SheetContent, SheetTitle } from './shadcn/sheet'
import { cn } from './shadcn/utils'

type Props = { open: boolean; onClose: () => void; title: string; side?: 'left' | 'right'; className?: string; children: ReactNode }

export function Drawer({ open, onClose, title, side = 'left', className, children }: Props) {
  return (
    <Sheet open={open} onOpenChange={(next) => (next ? undefined : onClose())}>
      <SheetContent side={side} aria-describedby={undefined} className={cn('gap-2 overflow-y-auto p-2 pb-4', side === 'left' ? 'rounded-r-lg' : 'rounded-l-lg', className)}>
        <SheetTitle className="sr-only">{title}</SheetTitle>
        {children}
      </SheetContent>
    </Sheet>
  )
}
