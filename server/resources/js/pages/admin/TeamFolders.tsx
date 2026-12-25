import { Head } from '@inertiajs/react'
import type { GroupView, StorageSummaryView, TeamFolderView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { TeamFoldersView } from '@/features/admin'
import { useT } from '@/i18n'

export default function TeamFolders({ folders, groups, summary }: { folders: TeamFolderView[]; groups: GroupView[]; summary: StorageSummaryView }) {
  const t = useT()
  return (
    <>
      <Head title={t('admin.nav.storage')} />
      <TeamFoldersView folders={folders} groups={groups} summary={summary} />
    </>
  )
}

TeamFolders.layout = SuiteLayout
