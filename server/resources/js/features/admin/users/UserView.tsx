import { useReducer } from 'react'
import { usePage } from '@inertiajs/react'
import type { AdminUser, GroupView, TeamFolderView, UserDetailView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Page } from '@/ui/Page'
import { noUserDialog, reduceUserDialog } from '../adminDialogState'
import { UserDialogs } from '../UserDialogs'
import { UserActivityCard } from './UserActivityCard'
import { UserGroupsCard } from './UserGroupsCard'
import { UserProfileCard } from './UserProfileCard'
import { FactorsCard, SessionsCard } from './UserSecurityCard'
import { ArrowLeftIcon } from 'lucide-react'

type Props = { detail: UserDetailView; groups: GroupView[]; users: AdminUser[]; teams: TeamFolderView[] }

export function UserView({ detail, groups, users, teams }: Props) {
  const t = useT()
  const me = usePage().props.me
  const [dialog, dispatch] = useReducer(reduceUserDialog, noUserDialog)
  const { user } = detail
  return (
    <Page
      title={user.displayName}
      lead={t('admin.user.lead')}
      actions={
        <Button variant="outlined" icon={ArrowLeftIcon} href="/admin/users">
          {t('admin.user.back')}
        </Button>
      }
    >
      <div className="grid items-start gap-4 lg:grid-cols-2">
        <div className="grid gap-4">
          <UserProfileCard user={user} self={me?.id === user.id} onAct={(kind) => dispatch({ type: 'open', dialog: { kind, user } })} />
          <UserGroupsCard userId={user.id} member={detail.groups} all={groups} />
        </div>
        <div className="grid gap-4">
          <FactorsCard id={user.id} name={user.displayName} factors={detail.factors} />
          <SessionsCard id={user.id} name={user.displayName} sessions={detail.sessions} />
          <UserActivityCard username={user.username} events={detail.events} />
        </div>
      </div>
      <UserDialogs dialog={dialog} users={users} teams={teams} onClose={() => dispatch({ type: 'close', dialog })} />
    </Page>
  )
}
