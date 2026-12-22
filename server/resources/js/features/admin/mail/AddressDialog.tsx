import { useState, type FormEvent } from 'react'
import { router } from '@inertiajs/react'
import type { MailDomainView, Person } from '@/types/api'
import { useT } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Dialog, DialogActions } from '@/ui/Dialog'
import { SelectField, TextField } from '@/ui/Fields'
import { notify } from '@/ui/hooks/snackbar'
import { addressApi } from './addressApi'

type Props = { domains: readonly MailDomainView[]; people: readonly Person[]; fixed: Person | null; onClose: () => void }

export function AddressDialog({ domains, people, fixed, onClose }: Props) {
  const t = useT()
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  async function submit(event: FormEvent<HTMLFormElement>): Promise<void> {
    event.preventDefault()
    const data = new FormData(event.currentTarget)
    setBusy(true)
    try {
      await addressApi.create({
        domainId: Number(data.get('domain')),
        localPart: String(data.get('localPart') ?? '').trim(),
        userId: fixed?.id ?? Number(data.get('person')),
        kind: String(data.get('kind')),
      })
      router.reload({ only: ['addresses'] })
      notify(t('admin.mail.address.added'))
      onClose()
    } catch (failure) {
      setError(failureText(t, failure))
    } finally {
      setBusy(false)
    }
  }
  return (
    <Dialog open onOpenChange={(open) => (open ? undefined : onClose())} title={t('admin.mail.address.add')} description={t('admin.mail.address.addBody')} width={480}>
      <form onSubmit={submit} className="grid gap-3">
        <TextField name="localPart" label={t('admin.mail.address.localPart')} error={error} autoFocus required autoComplete="off" />
        <SelectField name="domain" label={t('admin.mail.address.domain')}>
          {domains.map((domain) => (
            <option key={domain.id} value={domain.id}>
              {domain.name}
            </option>
          ))}
        </SelectField>
        {fixed ? null : (
          <SelectField name="person" label={t('admin.mail.address.person')}>
            {people.map((person) => (
              <option key={person.id} value={person.id}>
                {person.displayName} ({person.username})
              </option>
            ))}
          </SelectField>
        )}
        <SelectField name="kind" label={t('admin.mail.address.kind')}>
          <option value="alias">{t('admin.mail.address.alias')}</option>
          <option value="primary">{t('admin.mail.address.primary')}</option>
        </SelectField>
        <DialogActions>
          <Button onClick={onClose}>{t('common.cancel')}</Button>
          <Button type="submit" variant="filled" disabled={busy}>
            {t('admin.mail.address.add')}
          </Button>
        </DialogActions>
      </form>
    </Dialog>
  )
}
