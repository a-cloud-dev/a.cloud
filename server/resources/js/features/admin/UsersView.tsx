import { useReducer, useState } from 'react'
import { usePage } from '@inertiajs/react'
import type { AdminUser, DeletedAccountView, GroupView, InvitationView, TeamFolderView, UnmanagedResourceView, UserFilterView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { Page } from '@/ui/Page'
import { SegmentedControl } from '@/ui/SegmentedControl'
import { Card } from '@/ui/Card'
import { Toolbar } from '@/ui/Toolbar'
import { SearchField } from '@/ui/kit'
import { useDebouncedCallback } from '@/ui/hooks/debounce'
import { useListKeys } from '@/ui/hooks/useListKeys'
import { closes } from '@/ui/closes'
import { lazyView } from '@/ui/lazyView'
import { noUserDialog, reduceUserDialog } from './adminDialogState'
import { DeletedAccounts } from './DeletedAccounts'
import { UnmanagedThings } from './UnmanagedThings'
import { UserDialogs } from './lazyUserDialogs'
import { Invitations } from './users/Invitations'
import { UsersFilters } from './users/UsersFilters'
import { UsersTable } from './users/UsersTable'
import { isActive, NO_FILTERS, visitUsers } from './users/usersQuery'
import { ChevronLeftIcon, ChevronRightIcon, FileUpIcon, MailPlusIcon, UserPlusIcon } from 'lucide-react'

const ImportDialog = lazyView(() => import('./users/ImportDialog').then((module) => module.ImportDialog), null)
const InviteDialog = lazyView(() => import('./users/InviteDialog').then((module) => module.InviteDialog), null)

const PAGE_SIZE = 100

type Props = {
  users: AdminUser[]
  query: string
  offset: number
  hasMore: boolean
  deleted: DeletedAccountView[]
  unmanaged?: UnmanagedResourceView[]
  teams: TeamFolderView[]
  groups?: GroupView[]
  departments?: string[]
  invitations?: InvitationView[]
  filters?: UserFilterView
}

type Overlay = 'import' | 'invite' | null

export function UsersView({ users, query, offset, hasMore = false, deleted = [], unmanaged = [], teams = [], groups = [], departments = [], invitations = [], filters = NO_FILTERS }: Props) {
  const t = useT()
  const { me } = usePage().props
  const format = useFormat()
  const [dialog, dispatch] = useReducer(reduceUserDialog, noUserDialog)
  const [overlay, setOverlay] = useState<Overlay>(null)
  const [tab, setTab] = useState<'people' | 'invitations'>('people')
  const go = (next: Partial<{ q: string; offset: number; filters: UserFilterView }>) => visitUsers({ q: query, offset: 0, filters, ...next })
  useListKeys('[data-slot=search-field] input')
  const search = useDebouncedCallback((value: string) => go({ q: value.trim() }), 250)
  const filtered = query !== '' || isActive(filters)
  const add = (
    <Button variant="filled" icon={UserPlusIcon} onClick={() => dispatch({ type: 'open', dialog: { kind: 'create' } })}>
      {t('admin.users.add')}
    </Button>
  )
  const actions = (
    <>
      <Button variant="outlined" icon={FileUpIcon} onClick={() => setOverlay('import')}>
        {t('admin.users.import')}
      </Button>
      <Button variant="outlined" icon={MailPlusIcon} onClick={() => setOverlay('invite')}>
        {t('admin.users.invite')}
      </Button>
      {add}
    </>
  )
  return (
    <Page title={t('admin.users.title')} lead={t('admin.users.lead')}>
      <Toolbar label={t('admin.users.title')} end={actions}>
        <SegmentedControl
          label={t('admin.users.title')}
          value={tab}
          onChange={setTab}
          items={[
            { id: 'people', label: t('admin.users.tab.people') },
            { id: 'invitations', label: `${t('admin.users.tab.invitations')}${invitations.length > 0 ? ` (${invitations.length})` : ''}` },
          ]}
        />
        {tab === 'people' ? (
          <>
            <div className="w-full max-w-64">
              <SearchField label={t('admin.users.search')} placeholder={t('admin.users.search')} defaultValue={query} onChange={search} />
            </div>
            <UsersFilters filters={filters} groups={groups} departments={departments} onChange={(next) => go({ filters: next })} />
          </>
        ) : null}
      </Toolbar>
      {tab === 'invitations' ? (
        <Invitations invitations={invitations} onInvite={() => setOverlay('invite')} />
      ) : users.length === 0 ? (
        <Empty layout="note" title={t('admin.users.empty.title')} action={filtered ? undefined : add}>
          {query ? t('admin.users.empty.search', { q: query }) : filtered ? t('admin.users.filter.none') : t('admin.users.empty.body')}
        </Empty>
      ) : (
        <Card flush
          footer={
            <>
              <span className="mr-1 text-sm text-muted-foreground">{t('admin.users.range', { from: format.number(offset + 1), to: format.number(offset + users.length) })}</span>
              <IconButton icon={ChevronLeftIcon} label={t('common.previous')} disabled={offset === 0} onClick={() => go({ offset: Math.max(0, offset - PAGE_SIZE) })} />
              <IconButton icon={ChevronRightIcon} label={t('common.next')} disabled={!hasMore} onClick={() => go({ offset: offset + PAGE_SIZE })} />
            </>
          }
        >
          <UsersTable users={users} selfId={me?.id} onAct={(user, kind) => dispatch({ type: 'open', dialog: { kind, user } })} />
        </Card>
      )}
      {tab === 'people' ? <DeletedAccounts accounts={deleted} users={users} teams={teams} /> : null}
      {tab === 'people' ? <UnmanagedThings things={unmanaged} users={users.filter((user) => user.id !== me?.id && !user.isDisabled)} /> : null}
      <UserDialogs dialog={dialog} users={users} teams={teams} onClose={() => dispatch({ type: 'close', dialog })} />
      {overlay === 'import' ? <ImportDialog onClose={() => setOverlay(closes(overlay))} /> : null}
      {overlay === 'invite' ? <InviteDialog groups={groups} onClose={() => setOverlay(closes(overlay))} /> : null}
    </Page>
  )
}
