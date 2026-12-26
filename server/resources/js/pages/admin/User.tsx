import { Head } from '@inertiajs/react'
import type { AdminUser, GroupView, TeamFolderView, UserDetailView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { UserView } from '@/features/admin'

type Props = { detail: UserDetailView; groups: GroupView[]; users: AdminUser[]; teams: TeamFolderView[] }

export default function User(props: Props) {
  return (
    <>
      <Head title={props.detail.user.displayName} />
      <UserView key={props.detail.user.id} {...props} />
    </>
  )
}

User.layout = SuiteLayout
