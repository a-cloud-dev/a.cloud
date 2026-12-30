import { type ReactNode } from 'react'
import type { FormComponentProps } from '@inertiajs/core'
import { Form } from '@inertiajs/react'
import { useT } from '@/i18n'
import { serverError, shownErrors } from '@/i18n/serverErrors'
import { Button } from './Button'
import { Callout } from './Callout'
import { Dialog, DialogActions, type DialogProps } from './Dialog'
import { notify } from './dom/snackbar'

export type FormFields = Record<string, FormDataEntryValue | undefined>

type Shell = Pick<DialogProps, 'title' | 'description' | 'width' | 'fullOnPhone' | 'onClose'>
type Sent = Pick<FormComponentProps<FormFields>, 'action' | 'method' | 'transform'>

type Props = Shell & Sent & {
  submit: string
  ready?: boolean
  done?: string
  only?: string[]
  secondary?: ReactNode
  children: (error: (field: string) => string | null) => ReactNode
}

export function FormDialog({ action, method, transform, submit, ready = true, done, only, secondary, onClose, children, ...shell }: Props) {
  const t = useT()
  const finish = () => {
    onClose()
    if (done) notify(done)
  }
  return (
    <Dialog {...shell} onClose={onClose}>
      <Form<FormFields> action={action} method={method} transform={transform} className="grid gap-3" options={{ preserveScroll: true, preserveState: true, only }} onSuccess={finish}>
        {({ errors, processing }) => {
          const placed = new Set<string>()
          const fields = children((field) => {
            placed.add(field)
            return serverError(t, errors[field])
          })
          const homeless = shownErrors(errors).filter(([field]) => !placed.has(field))
          return (
            <>
              {fields}
              {homeless.map(([field, code]) => (
                <Callout key={field} tone="warning">
                  {serverError(t, code)}
                </Callout>
              ))}
              <DialogActions secondary={secondary}>
                <Button onClick={onClose}>{t('common.cancel')}</Button>
                <Button type="submit" variant="filled" disabled={processing || !ready}>
                  {submit}
                </Button>
              </DialogActions>
            </>
          )
        }}
      </Form>
    </Dialog>
  )
}
