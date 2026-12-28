import type { KeyboardEventHandler, ReactNode } from 'react'
import { Dialog as DialogPrimitive } from 'radix-ui'
import { useReturnFocus } from './hooks/useReturnFocus'
import { keepOpenOnToast } from './shadcn/toasts'

function focusSurface(event: Event) {
  event.preventDefault()
  if (event.currentTarget instanceof HTMLElement) event.currentTarget.focus()
}

export function FullscreenDialog({ label, onClose, onKeyDown, children }: { label: string; onClose: () => void; onKeyDown?: KeyboardEventHandler; children: ReactNode }) {
  const focus = useReturnFocus()
  const enter = (event: Event) => {
    focus.onOpenAutoFocus(event)
    focusSurface(event)
  }
  return (
    <DialogPrimitive.Root open onOpenChange={(open) => (open ? undefined : onClose())}>
      <DialogPrimitive.Portal>
        <DialogPrimitive.Content
          data-slot="fullscreen-dialog"
          aria-label={label}
          aria-describedby={undefined}
          onKeyDown={onKeyDown}
          {...focus}
          onOpenAutoFocus={enter}
          onInteractOutside={keepOpenOnToast}
          className="fixed inset-0 z-1300 flex flex-col overflow-y-auto bg-black text-white outline-none"
        >
          <DialogPrimitive.Title className="sr-only">{label}</DialogPrimitive.Title>
          {children}
        </DialogPrimitive.Content>
      </DialogPrimitive.Portal>
    </DialogPrimitive.Root>
  )
}
