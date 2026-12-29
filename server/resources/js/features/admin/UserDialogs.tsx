import { usePage } from '@inertiajs/react'
import type { AdminUser, TeamFolderView } from '@/types/api'
import { askWhenStale } from '@/http/confirmation'
import { useT } from '@/i18n'
import { Checkbox, TextField } from '@/ui/Fields'
import { FormDialog, type FormFields } from '@/ui/FormDialog'
import { SizeField } from '@/ui/SizeField'
import { quotaOf, type UserDialog } from './adminDialogState'
import { DeleteUserDialog } from './DeleteUserDialog'

type Props = { dialog: UserDialog; users: AdminUser[]; teams: TeamFolderView[]; onClose: () => void }

const textOf = (value: FormDataEntryValue | undefined) => String(value ?? '').trim()

const detailsOf = (data: FormFields) => ({
  displayName: textOf(data.displayName),
  email: textOf(data.email) || null,
  isAdmin: data.isAdmin !== undefined,
  quotaBytes: quotaOf(data.quota),
})

function Password({ label, error, autoFocus }: { label: string; error: string | null; autoFocus?: boolean }) {
  const t = useT()
  const { passwordMinLength } = usePage().props
  return <TextField name="password" type="password" label={label} helper={t('auth.setup.passwordHint', { n: passwordMinLength })} error={error} autoComplete="new-password" minLength={passwordMinLength} autoFocus={autoFocus} required />
}

export function UserDialogs({ dialog, users, teams, onClose }: Props) {
  const t = useT()
  switch (dialog.kind) {
    case 'none':
      return null
    case 'create':
      return (
        <FormDialog
          title={t('admin.users.add')}
          submit={t('admin.users.create')}
          done={t('admin.users.created')}
          action="/admin/users"
          method="post"
          width={520}
          transform={(data) => ({ ...detailsOf(data), username: textOf(data.username), password: String(data.password ?? '') })}
          onClose={onClose}
          refused={askWhenStale}
        >
          {(error) => (
            <>
              <TextField name="displayName" label={t('auth.setup.displayName')} error={error('displayName')} autoFocus required />
              <TextField name="username" label={t('auth.setup.username')} error={error('username')} autoComplete="off" required />
              <TextField name="email" type="email" label={t('admin.users.email')} error={error('email')} autoComplete="off" />
              <Password label={t('auth.password')} error={error('password')} />
              <SizeField name="quota" label={t('admin.users.quota')} error={error('quotaBytes')} />
              <Checkbox name="isAdmin" label={t('admin.users.makeAdmin')} />
            </>
          )}
        </FormDialog>
      )
    case 'edit': {
      const { user } = dialog
      return (
        <FormDialog
          title={t('admin.users.editTitle', { name: user.displayName })}
          submit={t('common.save')}
          done={t('admin.users.saved')}
          action={`/admin/users/${user.id}`}
          method="put"
          width={520}
          transform={(data) => ({ ...detailsOf(data), isDisabled: data.isDisabled !== undefined })}
          onClose={onClose}
          refused={askWhenStale}
        >
          {(error) => (
            <>
              <TextField name="displayName" label={t('auth.setup.displayName')} defaultValue={user.displayName} error={error('displayName')} autoFocus required />
              <TextField name="email" type="email" label={t('admin.users.email')} defaultValue={user.email ?? ''} error={error('email')} />
              <SizeField name="quota" label={t('admin.users.quota')} defaultValue={user.usage.quota} error={error('quotaBytes')} />
              <Checkbox name="isAdmin" label={t('admin.users.makeAdmin')} defaultChecked={user.isAdmin} />
              <Checkbox name="isDisabled" label={t('admin.users.suspendAccount')} defaultChecked={user.isDisabled} />
            </>
          )}
        </FormDialog>
      )
    }
    case 'reset': {
      const { user } = dialog
      return (
        <FormDialog
          title={t('admin.users.resetTitle', { name: user.displayName })}
          description={t('admin.users.resetBody')}
          submit={t('admin.users.resetPassword')}
          done={t('admin.users.passwordReset')}
          action={`/admin/users/${user.id}/password`}
          method="put"
          onClose={onClose}
          refused={askWhenStale}
        >
          {(error) => <Password label={t('account.security.new')} error={error('password')} autoFocus />}
        </FormDialog>
      )
    }
    case 'delete':
      return <DeleteUserDialog user={dialog.user} users={users} teams={teams} onClose={onClose} />
  }
}
