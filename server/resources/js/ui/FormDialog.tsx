import type { ReactNode } from 'react'
import type { FormComponentProps } from '@inertiajs/core'
import { Form } from '@inertiajs/react'
import { useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { Button } from './Button'
import { Dialog, DialogActions } from './Dialog'
import { notify } from './dom/snackbar'

export type FormFields = Record<string, FormDataEntryValue | undefined>
export type FieldError = (field: string) => string | null

type Props = Pick<FormComponentProps<FormFields>, 'action' | 'method' | 'transform'> & {
  title: string
  description?: string
  submit: string
  done?: string
  width?: number
  onClose: () => void
  children: (error: FieldError) => ReactNode
}

export function FormDialog({ title, description, submit, done, width, onClose, children, ...form }: Props) {
  const t = useT()
  const finish = () => {
    onClose()
    if (done) notify(done)
  }
  return (
    <Dialog open onOpenChange={(open) => (open ? undefined : onClose())} title={title} description={description} width={width}>
      <Form<FormFields> {...form} className="grid gap-3" options={{ preserveScroll: true, preserveState: true }} onSuccess={finish}>
        {({ errors, processing }) => (
          <>
            {children((field) => serverError(t, errors[field]))}
            <DialogActions>
              <Button onClick={onClose}>{t('common.cancel')}</Button>
              <Button type="submit" variant="filled" disabled={processing}>
                {submit}
              </Button>
            </DialogActions>
          </>
        )}
      </Form>
    </Dialog>
  )
}
