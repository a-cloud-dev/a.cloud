import { Link } from '@inertiajs/react'
import type { StorageSummaryView, StorageUserView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Card } from '@/ui/Card'
import { ProgressBar } from '@/ui/ProgressBar'
import { StatTile } from '@/ui/StatTile'
import { DatabaseIcon, HardDriveIcon, Trash2Icon } from 'lucide-react'

function UsageRow({ user }: { user: StorageUserView }) {
  const t = useT()
  const format = useFormat()
  const total = user.used + user.trashed
  const text = user.quota ? t('admin.storage.of', { used: format.bytes(total), quota: format.bytes(user.quota) }) : t('admin.storage.unlimited', { used: format.bytes(total) })
  return (
    <li className="flex min-h-row items-center gap-3 border-b border-border py-1 last:border-b-0">
      <Link href={`/admin/users?q=${encodeURIComponent(user.username)}`} className="min-w-0 flex-1 truncate text-sm no-underline hover:underline">
        {user.displayName}
      </Link>
      {user.quota ? <ProgressBar tone="meter" className="w-24 shrink-0" value={total / user.quota} label={t('admin.users.usageOf', { name: user.displayName })} /> : null}
      <span className="w-44 shrink-0 text-right text-sm text-muted-foreground">{text}</span>
    </li>
  )
}

function Users({ users, empty }: { users: StorageUserView[]; empty: string }) {
  if (users.length === 0) return <p className="text-sm text-muted-foreground">{empty}</p>
  return (
    <ul className="m-0 list-none p-0">
      {users.map((user) => (
        <UsageRow key={user.id} user={user} />
      ))}
    </ul>
  )
}

export function StorageSummary({ summary }: { summary: StorageSummaryView }) {
  const t = useT()
  const format = useFormat()
  const free = summary.diskFree !== null && summary.diskTotal !== null ? t('admin.storage.freeHint', { free: format.bytes(summary.diskFree), total: format.bytes(summary.diskTotal) }) : undefined
  return (
    <section aria-label={t('admin.storage.disk')} className="mb-6 grid gap-4">
      <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
        <StatTile icon={DatabaseIcon} label={t('admin.storage.used')} value={format.bytes(summary.used)} hint={t('admin.storage.usedHint')} />
        <StatTile icon={Trash2Icon} label={t('admin.storage.trash')} value={format.bytes(summary.trashed)} hint={t('admin.storage.trashHint')} />
        <StatTile icon={HardDriveIcon} label={t('admin.storage.free')} value={summary.diskFree === null ? '–' : format.bytes(summary.diskFree)} hint={free} />
      </div>
      <div className="grid gap-4 md:grid-cols-2">
        <Card title={t('admin.storage.top')} description={t('admin.storage.topBody')}>
          <Users users={summary.top} empty={t('admin.storage.noUsage')} />
        </Card>
        <Card title={t('admin.storage.near')} description={t('admin.storage.nearBody')}>
          <Users users={summary.nearQuota} empty={t('admin.storage.nearNone')} />
        </Card>
      </div>
    </section>
  )
}
