import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { AdminUser, DeletedAccountView, TeamFolderView } from '@/types/api'
import { useT } from '@/i18n'
import { Dialog } from '@/ui/Dialog'
import { RadioList } from '@/ui/RadioList'
import { ReceiverField } from './ReceiverField'
import { tellErrors } from './users/suspension'

type Props = { account: DeletedAccountView; users: AdminUser[]; teams: TeamFolderView[]; onClose: () => void }

export function NewReceiverDialog({ account, users, teams, onClose }: Props) {
  const t = useT()
  const [mode, setMode] = useState<'user' | 'team'>('user')
  const [target, setTarget] = useState<number | null>(null)
  const give = () =>
    router.delete(`/admin/users/${account.id}`, { data: { mode, targetId: target }, preserveScroll: true, preserveState: true, onSuccess: onClose, onError: tellErrors(t) })
  return (
    <Dialog onClose={onClose} title={t('admin.handing.title', { name: account.displayName })} confirm={{ label: t('admin.handing.give'), run: give, disabled: target === null }}>
      <div className="grid gap-4">
        <RadioList
          label={t('admin.users.fate.target')}
          value={mode}
          options={[
            { id: 'user', label: t('admin.users.fate.user') },
            { id: 'team', label: t('admin.users.fate.team') },
          ]}
          onChange={(next) => {
            setMode(next === 'team' ? 'team' : 'user')
            setTarget(null)
          }}
        />
        <ReceiverField mode={mode} leaver={account.id} users={users} teams={teams} value={target} onChange={setTarget} />
      </div>
    </Dialog>
  )
}
