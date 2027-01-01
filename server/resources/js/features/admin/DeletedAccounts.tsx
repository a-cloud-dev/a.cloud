import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { AdminUser, DeletedAccountView, TeamFolderView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { closes } from '@/ui/closes'
import { LeavingProgress } from './LeavingProgress'
import { NewReceiverDialog } from './NewReceiverDialog'
import { tellErrors } from './users/suspension'

const keep = { preserveScroll: true, preserveState: true } as const

type Props = { accounts: DeletedAccountView[]; users: AdminUser[]; teams: TeamFolderView[] }

const hasHandedOver = ({ leaving }: DeletedAccountView) => leaving?.receiver != null && leaving.done > 0

export function DeletedAccounts({ accounts, users, teams }: Props) {
  const t = useT()
  const format = useFormat()
  const [chosen, setChosen] = useState<DeletedAccountView | null>(null)
  const [orphan, setOrphan] = useState<DeletedAccountView | null>(null)
  if (accounts.length === 0) return null
  const purge = (account: DeletedAccountView) => router.delete(`/admin/users/${account.id}/purge`, { ...keep, onSuccess: () => setChosen(closes(account)), onError: tellErrors(t) })
  return (
    <Card title={t('admin.users.kept.title')} description={t('admin.users.kept.lead')} className="mt-6" flush>
      <ul>
        {accounts.map((account) => (
          <li key={account.id} className="flex flex-wrap items-center gap-3 border-t border-border px-4 py-2">
            <div className="min-w-60 flex-1">
              <p className="text-base">{account.displayName}</p>
              {account.leaving ? (
                <LeavingProgress leaving={account.leaving} kind="account" id={account.id} name={account.displayName} />
              ) : (
                <p className="text-sm text-muted-foreground">{t('admin.users.kept.detail', { files: account.files, size: format.bytes(account.bytes), date: format.date(account.purgeAt) })}</p>
              )}
            </div>
            {account.leaving?.hasAWayOut ? (
              <>
                <Button variant="outlined" onClick={() => setOrphan(account)}>
                  {t('admin.handing.choose')}
                </Button>
                <Button variant="danger" onClick={() => setChosen(account)}>
                  {t('admin.users.kept.purge')}
                </Button>
              </>
            ) : account.leaving ? null : (
              <>
                <Button variant="outlined" onClick={() => router.post(`/admin/users/${account.id}/restore`, {}, { ...keep, onError: tellErrors(t) })}>
                  {t('admin.users.kept.restore')}
                </Button>
                <Button variant="danger" onClick={() => setChosen(account)}>
                  {t('admin.users.kept.purge')}
                </Button>
              </>
            )}
          </li>
        ))}
      </ul>
      {orphan ? <NewReceiverDialog account={orphan} users={users} teams={teams} onClose={() => setOrphan(closes(orphan))} /> : null}
      {chosen ? (
        <ConfirmDialog
          title={t('admin.users.kept.purgeTitle', { name: chosen.displayName })}
          description={t(hasHandedOver(chosen) ? 'admin.users.kept.purgeHanded' : 'admin.users.kept.purgeBody', { files: format.number(chosen.files), folders: format.number(chosen.folders) })}
          confirmLabel={t('admin.users.kept.purge')}
          onConfirm={() => purge(chosen)}
          onCancel={() => setChosen(null)}
        />
      ) : null}
    </Card>
  )
}
