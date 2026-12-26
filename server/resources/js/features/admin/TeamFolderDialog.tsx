import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { GroupView, TeamFolderView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { TextField } from '@/ui/Fields'
import { FormDialog } from '@/ui/FormDialog'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { TeamFolderGroups } from './TeamFolderGroups'
import { folderOf, gigabytesFromBytes } from './teamFolderQuota'

type Props = { folder: TeamFolderView; groups: GroupView[]; onClose: () => void }

export function TeamFolderDialog({ folder, groups, onClose }: Props) {
  const t = useT()
  const [confirming, setConfirming] = useState(false)
  const address = `/admin/team-folders/${folder.id}`
  return (
    <FormDialog
      title={folder.name}
      description={t('admin.teams.editBody')}
      submit={t('admin.teams.save')}
      action={address}
      method="put"
      transform={folderOf}
      width={640}
      secondary={
        <Button variant="danger" onClick={() => setConfirming(true)}>
          {t('admin.teams.delete')}
        </Button>
      }
      onClose={onClose}
    >
      {(error) => (
        <div className="grid gap-5 pb-1">
          {confirming ? (
            <InlineConfirm
              title={t('admin.teams.deleteTitle', { name: folder.name })}
              description={t('admin.teams.deleteBody')}
              confirmLabel={t('admin.teams.delete')}
              onCancel={() => setConfirming(false)}
              onConfirm={() => router.delete(address, { preserveScroll: true, preserveState: true, onSuccess: onClose })}
            />
          ) : null}
          <div className="grid gap-3 sm:grid-cols-2">
            <TextField name="name" label={t('admin.teams.name')} defaultValue={folder.name} error={error('name')} required />
            <TextField name="quota" type="number" label={t('admin.teams.quota')} defaultValue={gigabytesFromBytes(folder.quotaBytes)} error={error('quotaBytes')} />
          </div>
          <TeamFolderGroups folder={folder} groups={groups} />
        </div>
      )}
    </FormDialog>
  )
}
