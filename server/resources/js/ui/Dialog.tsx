import type { ReactNode } from 'react'
import { Dialog as Root, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from './shadcn/dialog'
import { keepOpenOnToast } from './shadcn/toasts'
import { useIsPhone } from './hooks/useMediaQuery'
import { useReturnFocus } from './hooks/useReturnFocus'

type Props = {
  open: boolean
  onOpenChange: (open: boolean) => void
  title: string
  description?: string
  note?: string
  closeLabel?: string
  children?: ReactNode
  actions?: ReactNode
  secondary?: ReactNode
  width?: number
  fullOnPhone?: boolean
  focusFirstField?: boolean
}

export function Dialog({ open, onOpenChange, title, description, note, closeLabel, children, actions, secondary, width, fullOnPhone, focusFirstField = true }: Props) {
  const full = useIsPhone() && fullOnPhone === true
  const focus = useReturnFocus()
  return (
    <Root open={open} onOpenChange={onOpenChange}>
      <DialogContent
        closeLabel={closeLabel}
        className={full ? 'top-0 left-0 h-dvh max-h-dvh w-full max-w-none translate-x-0 translate-y-0 content-start rounded-none border-0' : undefined}
        style={full ? undefined : { maxWidth: `min(calc(100vw - 2rem), ${width ?? 560}px)` }} onInteractOutside={keepOpenOnToast}
        onOpenAutoFocus={(event) => {
          focus.remember()
          if (!focusFirstField) event.preventDefault()
        }}
        onCloseAutoFocus={focus.restore} {...(description ? {} : { 'aria-describedby': undefined })}>
        <DialogHeader>
          <div className="flex items-baseline gap-3">
            <DialogTitle className="min-w-0 flex-1">{title}</DialogTitle>
            {note ? <span className="shrink-0 text-xs text-subtle">{note}</span> : null}
          </div>
          {description ? <DialogDescription>{description}</DialogDescription> : null}
        </DialogHeader>
        {children ? <div className="min-w-0">{children}</div> : null}
        {actions ? <DialogFooter>{secondary ? <div className="sm:mr-auto">{secondary}</div> : null}{actions}</DialogFooter> : null}
      </DialogContent>
    </Root>
  )
}

export function DialogActions({ children }: { children: ReactNode }) {
  return <DialogFooter>{children}</DialogFooter>
}
