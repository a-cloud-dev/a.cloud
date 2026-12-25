import { Form, usePage } from '@inertiajs/react'
import type { AdminUser, TeamFolderView } from '@/types/api'
import { DeleteUserDialog } from './DeleteUserDialog'
import { notify } from '@/ui/hooks/snackbar'
import { tNow, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Dialog, DialogActions } from '@/ui/Dialog'
import { Checkbox, TextField } from '@/ui/Fields'
import { quotaToBytes, quotaToGb, type UserDialog } from './adminDialogState'
import { serverError } from '@/i18n/serverErrors'

const OPTIONS = { preserveScroll: true, preserveState: true } as const

function emailOf(value: FormDataEntryValue | undefined): string | null {
  return typeof value === 'string' && value.trim() !== '' ? value.trim() : null
}

type Props = { dialog: UserDialog; users: AdminUser[]; teams: TeamFolderView[]; onClose: () => void }

export function UserDialogs({ dialog, users, teams, onClose }: Props) {
  const t = useT()
  const { passwordMinLength } = usePage().props
  const close = (open: boolean) => (open ? undefined : onClose())
  switch (dialog.kind) {
    case 'none':
      return null
    case 'create':
      return (
        <Dialog open onOpenChange={close} title={t('admin.users.add')} width={520}>
          <Form
            action="/admin/users"
            method="post"
            className="grid gap-3"
            options={OPTIONS}
            transform={(data) => ({
              username: String(data.username ?? '').trim(),
              displayName: String(data.displayName ?? '').trim(),
              email: emailOf(data.email),
              password: String(data.password ?? ''),
              isAdmin: data.isAdmin !== undefined,
              quotaBytes: quotaToBytes(data.quota),
            })}
            onSuccess={() => {
              onClose()
              notify(tNow('admin.users.created'))
            }}
          >
            {({ errors, processing }) => (
              <>
                <TextField name="displayName" label={t('auth.setup.displayName')} error={serverError(t, errors.displayName)} autoFocus required />
                <TextField name="username" label={t('auth.setup.username')} error={serverError(t, errors.username)} autoComplete="off" required />
                <TextField name="email" type="email" label={t('admin.users.email')} error={serverError(t, errors.email)} autoComplete="off" />
                <TextField name="password" type="password" label={t('auth.password')} helper={t('auth.setup.passwordHint', { n: passwordMinLength })} error={serverError(t, errors.password)} autoComplete="new-password" minLength={passwordMinLength} required />
                <TextField name="quota" label={t('admin.users.quota')} helper={t('admin.users.quotaHint')} inputMode="decimal" error={serverError(t, errors.quotaBytes)} />
                <Checkbox name="isAdmin" label={t('admin.users.makeAdmin')} />
                <DialogActions>
                  <Button onClick={onClose}>{t('common.cancel')}</Button>
                  <Button type="submit" variant="filled" disabled={processing}>
                    {t('admin.users.create')}
                  </Button>
                </DialogActions>
              </>
            )}
          </Form>
        </Dialog>
      )
    case 'edit': {
      const { user } = dialog
      return (
        <Dialog open onOpenChange={close} title={t('admin.users.editTitle', { name: user.displayName })} width={520}>
          <Form
            action={`/admin/users/${user.id}`}
            method="put"
            className="grid gap-3"
            options={OPTIONS}
            transform={(data) => ({
              displayName: String(data.displayName ?? '').trim(),
              email: emailOf(data.email),
              isAdmin: data.isAdmin !== undefined,
              isDisabled: data.isDisabled !== undefined,
              quotaBytes: quotaToBytes(data.quota),
            })}
            onSuccess={() => {
              onClose()
              notify(tNow('admin.users.saved'))
            }}
          >
            {({ errors, processing }) => (
              <>
                <TextField name="displayName" label={t('auth.setup.displayName')} defaultValue={user.displayName} error={serverError(t, errors.displayName)} autoFocus required />
                <TextField name="email" type="email" label={t('admin.users.email')} defaultValue={user.email ?? ''} error={serverError(t, errors.email)} />
                <TextField name="quota" label={t('admin.users.quota')} helper={t('admin.users.quotaHint')} inputMode="decimal" defaultValue={quotaToGb(user.usage.quota)} error={serverError(t, errors.quotaBytes)} />
                <Checkbox name="isAdmin" label={t('admin.users.makeAdmin')} defaultChecked={user.isAdmin} />
                <Checkbox name="isDisabled" label={t('admin.users.suspendAccount')} defaultChecked={user.isDisabled} />
                <DialogActions>
                  <Button onClick={onClose}>{t('common.cancel')}</Button>
                  <Button type="submit" variant="filled" disabled={processing}>
                    {t('common.save')}
                  </Button>
                </DialogActions>
              </>
            )}
          </Form>
        </Dialog>
      )
    }
    case 'reset': {
      const { user } = dialog
      return (
        <Dialog open onOpenChange={close} title={t('admin.users.resetTitle', { name: user.displayName })} description={t('admin.users.resetBody')}>
          <Form
            action={`/admin/users/${user.id}/password`}
            method="put"
            className="grid gap-3"
            options={OPTIONS}
            onSuccess={() => {
              onClose()
              notify(tNow('admin.users.passwordReset'))
            }}
          >
            {({ errors, processing }) => (
              <>
                <TextField name="password" type="password" label={t('account.security.new')} helper={t('auth.setup.passwordHint', { n: passwordMinLength })} error={serverError(t, errors.password)} autoComplete="new-password" minLength={passwordMinLength} autoFocus required />
                <DialogActions>
                  <Button onClick={onClose}>{t('common.cancel')}</Button>
                  <Button type="submit" variant="filled" disabled={processing}>
                    {t('admin.users.resetPassword')}
                  </Button>
                </DialogActions>
              </>
            )}
          </Form>
        </Dialog>
      )
    }
    case 'delete':
      return <DeleteUserDialog user={dialog.user} users={users} teams={teams} onClose={onClose} />
  }
}
