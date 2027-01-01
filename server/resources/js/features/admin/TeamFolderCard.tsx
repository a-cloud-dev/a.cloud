import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { GroupView, TeamFolderView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Icon } from '@/ui/Icon'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { ProgressBar } from '@/ui/ProgressBar'
import { StatusChip, Tag } from '@/ui/kit'
import { closes } from '@/ui/closes'
import { LeavingProgress } from './LeavingProgress'
import { TeamFolderDialog } from './TeamFolderDialog'
import { tellErrors } from './users/suspension'
import { FolderSymlinkIcon, PencilIcon } from 'lucide-react'

const keep = { preserveScroll: true, preserveState: true } as const

export function TeamFolderCard({ folder, groups }: { folder: TeamFolderView; groups: GroupView[] }) {
  const t = useT()
  const format = useFormat()
  const [dialog, setDialog] = useState<'edit' | 'purge' | null>(null)
  const isDeleted = folder.deletedAt !== null
  const quota = folder.quotaBytes === null ? t('admin.teams.noQuota') : t('admin.teams.quotaOf', { used: format.bytes(folder.used), quota: format.bytes(folder.quotaBytes) })
  return (
    <li aria-label={folder.name} className="flex flex-wrap items-center gap-3 border-b border-border px-3 py-2 last:border-0">
      <Icon icon={FolderSymlinkIcon} size={16} className="text-muted-foreground" />
      <div className="min-w-60 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <p className="text-base font-medium">{folder.name}</p>
          {isDeleted ? <StatusChip label={t('admin.teams.deleted')} signal="red" /> : null}
          {folder.groups.map((granted) => (
            <Tag key={granted.groupId}>{`${granted.name} · ${t(`admin.teams.role.${granted.role}`)}`}</Tag>
          ))}
          {!isDeleted && folder.groups.length === 0 ? <span className="text-sm text-muted-foreground">{t('admin.teams.noGroups')}</span> : null}
        </div>
        {folder.leaving ? (
          <LeavingProgress leaving={folder.leaving} kind="folder" id={folder.id} name={folder.name} />
        ) : (
          <p className="text-sm text-muted-foreground">{quota}</p>
        )}
        {folder.quotaBytes && !folder.leaving ? <ProgressBar tone="meter" className="mt-1 max-w-60" value={folder.used / folder.quotaBytes} label={t('admin.users.usageOf', { name: folder.name })} /> : null}
      </div>
      {folder.leaving ? null : isDeleted ? (
        <>
          <Button variant="outlined" onClick={() => router.post(`/admin/team-folders/${folder.id}/restore`, {}, { ...keep, onError: tellErrors(t) })}>
            {t('admin.teams.restore')}
          </Button>
          <Button variant="danger" onClick={() => setDialog('purge')}>
            {t('admin.teams.purge')}
          </Button>
        </>
      ) : (
        <Button variant="outlined" icon={PencilIcon} onClick={() => setDialog('edit')}>
          {t('admin.teams.edit')}
        </Button>
      )}
      {dialog === 'edit' ? <TeamFolderDialog folder={folder} groups={groups} onClose={() => setDialog(closes(dialog))} /> : null}
      {dialog === 'purge' ? (
        <InlineConfirm
          title={t('admin.teams.purgeTitle', { name: folder.name })}
          description={t('admin.teams.purgeBody')}
          confirmLabel={t('admin.teams.purge')}
          onCancel={() => setDialog(null)}
          onConfirm={() => router.delete(`/admin/team-folders/${folder.id}/purge`, { ...keep, onSuccess: () => setDialog(closes(dialog)) })}
        />
      ) : null}
    </li>
  )
}
