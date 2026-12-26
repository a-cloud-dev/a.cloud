import { useReducer, type FormEvent } from 'react'
import { router } from '@inertiajs/react'
import { httpApi } from '@/http/client'
import type { CreatedInvitation, GroupView } from '@/types/api'
import { useT } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { CopyField } from '@/ui/CopyField'
import { Dialog, DialogActions } from '@/ui/Dialog'
import { Checkbox, SelectField, TextField } from '@/ui/Fields'
import { notify } from '@/ui/dom/snackbar'
import { quotaToBytes } from '../adminDialogState'

const DAYS = [1, 7, 14, 30] as const

type State = { error: string | null; busy: boolean; created: CreatedInvitation | null }
type Event = { type: 'start' } | { type: 'failed'; error: string } | { type: 'created'; result: CreatedInvitation }

const initial: State = { error: null, busy: false, created: null }

function reduce(state: State, event: Event): State {
  switch (event.type) {
    case 'start':
      return { ...state, busy: true, error: null }
    case 'failed':
      return { ...state, busy: false, error: event.error }
    case 'created':
      return { ...state, busy: false, created: event.result }
  }
}

export function InviteDialog({ groups, onClose }: { groups: GroupView[]; onClose: () => void }) {
  const t = useT()
  const [{ error, busy, created }, dispatch] = useReducer(reduce, initial)
  async function submit(event: FormEvent<HTMLFormElement>): Promise<void> {
    event.preventDefault()
    const data = new FormData(event.currentTarget)
    dispatch({ type: 'start' })
    try {
      const result = await httpApi.createInvitation({
        email: String(data.get('email') ?? '').trim(),
        displayName: String(data.get('displayName') ?? '').trim(),
        groupIds: groups.filter((group) => data.get(`group-${group.id}`) !== null).map((group) => group.id),
        quotaBytes: quotaToBytes(data.get('quota') ?? undefined),
        validDays: Number(data.get('days')),
      })
      router.reload({ only: ['invitations'] })
      notify(t('admin.invite.created'))
      dispatch({ type: 'created', result })
    } catch (failure) {
      dispatch({ type: 'failed', error: failureText(t, failure) })
    }
  }
  return (
    <Dialog open onOpenChange={(open) => (open ? undefined : onClose())} title={t('admin.invite.title')} description={created ? undefined : t('admin.invite.lead')} width={520}>
      {created ? (
        <div className="grid gap-3">
          <CopyField label={t('admin.invite.link')} value={created.link} copyLabel={t('common.copy')} copiedLabel={t('common.copied')} failedLabel={t('error.generic')} />
          <Callout title={t('admin.invite.link')}>{t('admin.invite.linkNote')}</Callout>
          <DialogActions>
            <Button variant="filled" onClick={onClose}>
              {t('common.close')}
            </Button>
          </DialogActions>
        </div>
      ) : (
        <form onSubmit={submit} className="grid gap-3">
          <TextField name="email" type="email" label={t('admin.invite.email')} error={error} autoFocus required autoComplete="off" />
          <TextField name="displayName" label={t('admin.invite.name')} autoComplete="off" />
          {groups.length > 0 ? (
            <fieldset className="grid gap-1">
              <legend className="mb-1 text-xs font-medium text-muted-foreground">{t('admin.invite.groups')}</legend>
              {groups.map((group) => (
                <Checkbox key={group.id} name={`group-${group.id}`} label={group.name} />
              ))}
            </fieldset>
          ) : null}
          <TextField name="quota" label={t('admin.invite.quota')} inputMode="decimal" />
          <SelectField name="days" label={t('admin.invite.valid')} defaultValue="7">
            {DAYS.map((days) => (
              <option key={days} value={days}>
                {t('admin.invite.days', { n: days })}
              </option>
            ))}
          </SelectField>
          <DialogActions>
            <Button onClick={onClose}>{t('common.cancel')}</Button>
            <Button type="submit" variant="filled" disabled={busy}>
              {t('admin.invite.create')}
            </Button>
          </DialogActions>
        </form>
      )}
    </Dialog>
  )
}
