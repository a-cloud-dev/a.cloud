import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { AdminUser, DeletionMode, TeamFolderView } from '@/types/api'
import { useT } from '@/i18n'
import { Dialog } from '@/ui/Dialog'
import { SelectField } from '@/ui/Fields'
import { RadioList } from '@/ui/RadioList'
import { DeletionPlan } from './DeletionPlan'
import { nameAmong } from './users/nameAmong'
import { tellErrors } from './users/suspension'

type Props = { user: AdminUser; users: AdminUser[]; teams: TeamFolderView[]; onClose: () => void }

function isMode(value: string): value is DeletionMode {
  return value === 'keep' || value === 'user' || value === 'team'
}

export function DeleteUserDialog({ user, users, teams, onClose }: Props) {
  const t = useT()
  const [mode, setMode] = useState<DeletionMode>('keep')
  const [target, setTarget] = useState<number | ''>('')
  const options = mode === 'user' ? users.filter((other) => other.id !== user.id && !other.isDisabled).map((other) => ({ id: other.id, label: nameAmong(users, other) })) : teams.map((team) => ({ id: team.id, label: team.name }))
  const ready = mode === 'keep' || target !== ''
  const remove = () =>
    router.delete(`/admin/users/${user.id}`, {
      data: { mode, targetId: mode === 'keep' || target === '' ? null : target },
      preserveScroll: true,
      onSuccess: onClose,
      onError: tellErrors(t),
    })
  return (
    <Dialog
      onClose={onClose}
      title={t('admin.users.deleteTitle', { name: user.displayName })}
      description={t('admin.users.deleteBody')}
      confirm={{ label: t('admin.users.delete'), run: remove, disabled: !ready, danger: true }}
    >
      <div className="grid gap-4">
        <DeletionPlan id={user.id} />
        <div className="grid gap-1">
          <p className="text-sm font-medium">{t('admin.users.fate.title')}</p>
          <RadioList
            label={t('admin.users.fate.title')}
            value={mode}
            options={[
              { id: 'keep', label: t('admin.users.fate.keep') },
              { id: 'user', label: t('admin.users.fate.user'), hint: t('admin.users.fate.userHint') },
              { id: 'team', label: t('admin.users.fate.team'), hint: t('admin.users.fate.teamHint') },
            ]}
            onChange={(next) => {
              if (isMode(next)) {
                setMode(next)
                setTarget('')
              }
            }}
          />
        </div>
        {mode === 'keep' ? null : (
          <SelectField label={t('admin.users.fate.target')} value={target} onChange={(event) => setTarget(Number(event.target.value))}>
            {target === '' ? (
              <option value="" disabled>
                —
              </option>
            ) : null}
            {options.map((option) => (
              <option key={option.id} value={option.id}>
                {option.label}
              </option>
            ))}
          </SelectField>
        )}
      </div>
    </Dialog>
  )
}
