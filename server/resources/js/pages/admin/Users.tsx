import { Head } from '@inertiajs/react'
import type { AdminUser, DeletedAccountView, GroupView, InvitationView, TeamFolderView, UserFilterView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { UsersView } from '@/features/admin'
import { useT } from '@/i18n'

type Props = { users: AdminUser[]; query: string; offset: number; hasMore: boolean; deleted: DeletedAccountView[]; teams: TeamFolderView[]; groups: GroupView[]; invitations: InvitationView[]; filters: UserFilterView }

export default function Users(props: Props) {
  const t = useT()
  return (
    <>
      <Head title={t('admin.nav.users')} />
      <UsersView {...props} />
    </>
  )
}

Users.layout = SuiteLayout
