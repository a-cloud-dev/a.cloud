import type { ReactNode } from 'react'
import { Dialog as Root, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from './shadcn/dialog'
import { keepLegacyPopups } from './shadcn/legacy'
import { useIsPhone } from './hooks/useMediaQuery'
import { useReturnFocus } from './hooks/useReturnFocus'

type Props = {
  open: boolean
  onOpenChange: (open: boolean) => void
  title: string
  description?: string
  closeLabel?: string
  children?: ReactNode
  actions?: ReactNode
  width?: number
  fullOnPhone?: boolean
  focusFirstField?: boolean
}

export function Dialog({ open, onOpenChange, title, description, closeLabel, children, actions, width, fullOnPhone, focusFirstField = true }: Props) {
  const full = useIsPhone() && fullOnPhone === true
  const focus = useReturnFocus()
  return (
    <Root open={open} onOpenChange={onOpenChange}>
      <DialogContent
        closeLabel={closeLabel}
        className={full ? 'top-0 left-0 h-dvh max-h-dvh w-full max-w-none translate-x-0 translate-y-0 content-start rounded-none border-0' : undefined}
        style={full ? undefined : { maxWidth: `min(calc(100vw - 2rem), ${width ?? 560}px)` }} onInteractOutside={keepLegacyPopups}
        onOpenAutoFocus={(event) => {
          focus.remember()
          if (!focusFirstField) event.preventDefault()
        }}
        onCloseAutoFocus={focus.restore} {...(description ? {} : { 'aria-describedby': undefined })}>
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
          {description ? <DialogDescription>{description}</DialogDescription> : null}
        </DialogHeader>
        {children ? <div className="min-w-0">{children}</div> : null}
        {actions ? <DialogFooter>{actions}</DialogFooter> : null}
      </DialogContent>
    </Root>
  )
}

export function DialogActions({ children }: { children: ReactNode }) {
  return <DialogFooter>{children}</DialogFooter>
}
