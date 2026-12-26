import { useState } from 'react'
import type { GroupView, StorageSummaryView, TeamFolderView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Empty } from '@/ui/Empty'
import { TextField } from '@/ui/Fields'
import { FormDialog } from '@/ui/FormDialog'
import { List } from '@/ui/List'
import { Page } from '@/ui/Page'
import { Toolbar } from '@/ui/Toolbar'
import { StorageSummary } from './storage/StorageSummary'
import { TeamFolderCard } from './TeamFolderCard'
import { bytesFromGigabytes } from './teamFolderQuota'
import { PlusIcon } from 'lucide-react'

export function TeamFoldersView({ folders, groups, summary }: { folders: TeamFolderView[]; groups: GroupView[]; summary: StorageSummaryView }) {
  const t = useT()
  const [creating, setCreating] = useState(false)

  const add = (
    <Button variant="filled" icon={PlusIcon} onClick={() => setCreating(true)}>
      {t('admin.teams.create')}
    </Button>
  )
  return (
    <Page title={t('admin.teams.title')} lead={t('admin.teams.lead')}>
      <StorageSummary summary={summary} />
      <h2 className="mb-2 text-sm font-medium text-muted-foreground">{t('admin.storage.teamsTitle')}</h2>
      <Toolbar label={t('admin.teams.title')} end={add}>
        <span className="text-sm text-muted-foreground">{t('admin.teams.count', { n: folders.length })}</span>
      </Toolbar>
      <div className="grid gap-4">
        {folders.some((folder) => folder.deletedAt !== null) ? <Callout>{t('admin.teams.deletedNote')}</Callout> : null}
        {folders.length === 0 ? (
          <Empty layout="note" title={t('admin.teams.empty')} action={add}>
            {t('admin.teams.emptyBody')}
          </Empty>
        ) : (
          <List label={t('admin.teams.title')} className="divide-y-0">
            {folders.map((folder) => (
              <TeamFolderCard key={folder.id} folder={folder} groups={groups} />
            ))}
          </List>
        )}
      </div>
      {creating ? (
        <FormDialog
          title={t('admin.teams.create')}
          description={t('admin.teams.createBody')}
          submit={t('admin.teams.create')}
          action="/admin/team-folders"
          method="post"
          width={480}
          transform={({ name, quota }) => ({ name, quotaBytes: bytesFromGigabytes(String(quota ?? '')) })}
          onClose={() => setCreating(false)}
        >
          {(error) => (
            <>
              <TextField name="name" label={t('admin.teams.name')} required autoFocus error={error('name')} />
              <TextField name="quota" type="number" label={t('admin.teams.quota')} error={error('quotaBytes')} />
            </>
          )}
        </FormDialog>
      ) : null}
    </Page>
  )
}
