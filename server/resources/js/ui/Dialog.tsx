import type { ReactNode } from 'react'
import { useT } from '@/i18n'
import { Button, Tip } from './Button'
import { Dialog as Root, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from './shadcn/dialog'
import { giveFocus } from './dom/returnFocus'
import { useIsPhone } from './hooks/useMediaQuery'
import { useReturnFocus } from './hooks/useReturnFocus'

type Confirm = { label: string; cancel?: string; disabled?: boolean; reason?: string; danger?: boolean } & ({ run: () => void } | { form: string })

export type DialogProps = {
  open?: boolean
  onClose: () => void
  title: string
  description?: string
  note?: string
  cross?: 'close' | 'cancel'
  children?: ReactNode
  confirm?: Confirm
  actions?: ReactNode
  width?: number
  fullOnPhone?: boolean
  focusFirstField?: boolean | 'asked' | (() => void)
}

export function Dialog({ open = true, onClose, title, description, note, cross, children, confirm, actions, width, fullOnPhone, focusFirstField = true }: DialogProps) {
  const full = useIsPhone() && fullOnPhone === true
  const focus = useReturnFocus()
  const buttons = confirm ? <ConfirmButtons {...confirm} onCancel={onClose} /> : actions
  return (
    <Root open={open} onOpenChange={(next) => (next ? undefined : onClose())}>
      <DialogContent
        cross={cross}
        className={full ? 'top-0 left-0 h-dvh max-h-dvh w-full max-w-none translate-x-0 translate-y-0 content-start rounded-none border-0' : undefined}
        style={full ? undefined : { maxWidth: `min(calc(100vw - 2rem), ${width ?? 560}px)` }}
        {...focus}
        onEscapeKeyDown={(event) => (event.target instanceof Element && event.target.closest('[data-slot=name-field]') ? event.preventDefault() : undefined)}
        onOpenAutoFocus={(event) => {
          focus.onOpenAutoFocus(event)
          if (focusFirstField === true) return
          event.preventDefault()
          if (typeof focusFirstField === 'function') focusFirstField()
          else if (focusFirstField && event.target instanceof HTMLElement) giveFocus(event.target)
        }}
        {...(description ? {} : { 'aria-describedby': undefined })}>
        <DialogHeader className={cross && 'pr-8'}>
          <div className="flex items-baseline gap-3">
            <DialogTitle className="min-w-0 flex-1">{title}</DialogTitle>
            {note ? <span className="shrink-0 text-xs text-subtle">{note}</span> : null}
          </div>
          {description ? <DialogDescription>{description}</DialogDescription> : null}
        </DialogHeader>
        {children ? <div className="min-w-0">{children}</div> : null}
        {buttons ? <DialogFooter>{buttons}</DialogFooter> : null}
      </DialogContent>
    </Root>
  )
}

function ConfirmButtons({ label, cancel, disabled, reason, danger, onCancel, ...does }: Confirm & { onCancel: () => void }) {
  const t = useT()
  const act = 'form' in does ? { type: 'submit' as const, form: does.form } : { onClick: does.run }
  const button = (
    <Button variant={danger ? 'danger' : 'filled'} disabled={disabled} {...act}>
      {label}
    </Button>
  )
  return (
    <>
      <Button onClick={onCancel}>{cancel ?? t('common.cancel')}</Button>
      {disabled && reason ? (
        <Tip label={reason}>
          <span data-slot="dialog-reason" tabIndex={0} aria-label={reason} className="flex flex-col rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring/40">
            {button}
          </span>
        </Tip>
      ) : (
        button
      )}
    </>
  )
}

export function DialogActions({ secondary, children }: { secondary?: ReactNode; children: ReactNode }) {
  return (
    <DialogFooter>
      {secondary ? <div className="sm:mr-auto">{secondary}</div> : null}
      {children}
    </DialogFooter>
  )
}
