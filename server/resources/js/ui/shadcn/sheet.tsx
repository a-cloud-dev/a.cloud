import type { ComponentProps } from 'react'
import { Dialog as SheetPrimitive } from 'radix-ui'
import { keepOpenOnToast } from './toasts'
import { cn } from './utils'

export function Sheet(props: ComponentProps<typeof SheetPrimitive.Root>) {
  return <SheetPrimitive.Root data-slot="sheet" {...props} />
}

export function SheetTitle({ className, ...props }: ComponentProps<typeof SheetPrimitive.Title>) {
  return <SheetPrimitive.Title data-slot="sheet-title" className={cn('text-base font-semibold', className)} {...props} />
}

const SIDES = {
  left: 'inset-y-0 left-0 w-80 max-w-[86vw] border-r border-border',
  right: 'inset-y-0 right-0 w-80 max-w-[86vw] border-l border-border',
  bottom: 'inset-x-0 bottom-0 max-h-[70dvh] border-t border-border',
}

export function SheetContent({ className, side = 'left', ...props }: ComponentProps<typeof SheetPrimitive.Content> & { side?: 'left' | 'right' | 'bottom' }) {
  return (
    <SheetPrimitive.Portal>
      <SheetPrimitive.Overlay data-slot="sheet-overlay" className="fixed inset-0 z-1300 bg-foreground/25 data-[state=open]:animate-in data-[state=closed]:animate-out" />
      <SheetPrimitive.Content
        data-slot="sheet-content"
        className={cn('fixed z-1300 flex flex-col bg-sidebar shadow-lg outline-none data-[state=open]:animate-in data-[state=closed]:animate-out', SIDES[side], className)}
        onInteractOutside={keepOpenOnToast}
        {...props}
      />
    </SheetPrimitive.Portal>
  )
}
