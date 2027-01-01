import { router } from '@inertiajs/react'
import type { DeletedAccountView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { LeavingProgress } from './LeavingProgress'
import { tellErrors } from './users/suspension'

const keep = { preserveScroll: true, preserveState: true } as const

export function DeletedAccounts({ accounts }: { accounts: DeletedAccountView[] }) {
  const t = useT()
  const format = useFormat()
  if (accounts.length === 0) return null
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
            {account.leaving ? null : (
              <>
                <Button variant="outlined" onClick={() => router.post(`/admin/users/${account.id}/restore`, {}, { ...keep, onError: tellErrors(t) })}>
                  {t('admin.users.kept.restore')}
                </Button>
                <Button variant="danger" onClick={() => router.delete(`/admin/users/${account.id}/purge`, { ...keep, onError: tellErrors(t) })}>
                  {t('admin.users.kept.purge')}
                </Button>
              </>
            )}
          </li>
        ))}
      </ul>
    </Card>
  )
}
