import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { AdminUser, DeletionMode, TeamFolderView } from '@/types/api'
import { useT } from '@/i18n'
import { Dialog } from '@/ui/Dialog'
import { RadioList } from '@/ui/RadioList'
import { DeletionPlan } from './DeletionPlan'
import { ReceiverField } from './ReceiverField'
import { tellErrors } from './users/suspension'

type Props = { user: AdminUser; users: AdminUser[]; teams: TeamFolderView[]; onClose: () => void }

function isMode(value: string): value is DeletionMode {
  return value === 'keep' || value === 'user' || value === 'team'
}

export function DeleteUserDialog({ user, users, teams, onClose }: Props) {
  const t = useT()
  const [mode, setMode] = useState<DeletionMode>('keep')
  const [target, setTarget] = useState<number | null>(null)
  const ready = mode === 'keep' || target !== null
  const remove = () =>
    router.delete(`/admin/users/${user.id}`, {
      data: { mode, targetId: mode === 'keep' ? null : target },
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
                setTarget(null)
              }
            }}
          />
        </div>
        <ReceiverField mode={mode} leaver={user.id} users={users} teams={teams} value={target} onChange={setTarget} />
      </div>
    </Dialog>
  )
}
