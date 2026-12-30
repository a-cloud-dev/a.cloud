import { router } from '@inertiajs/react'
import type { AdminUser } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { useShowsPosition } from '@/http/useShowsPosition'
import { Avatar } from '@/ui/Avatar'
import { Button, IconButton } from '@/ui/Button'
import { Menu } from '@/ui/Menu'
import { ProgressBar } from '@/ui/ProgressBar'
import { HOVER_ACTION, ROW_CLASS } from '@/ui/Toolbar'
import { openRow } from '@/ui/hooks/useListKeys'
import { StatusChip, Tag } from '@/ui/kit'
import { ActionCell, ActionHead, Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/ui/Table'
import { EllipsisVerticalIcon, ExternalLinkIcon, PencilIcon, RotateCcwKeyIcon, Trash2Icon, UserCheckIcon, UserXIcon } from 'lucide-react'
import { toggleSuspension } from './suspension'

type RowAction = 'edit' | 'reset' | 'delete'

const confirmAddress = (user: AdminUser) => router.post(`/admin/users/${user.id}/email-confirmation`, {}, { preserveScroll: true })

const open = (user: AdminUser) => router.visit(`/admin/users/${user.id}`)

function Row({ user, self, onAct }: { user: AdminUser; self: boolean; onAct: (kind: RowAction) => void }) {
  const t = useT()
  const showsPosition = useShowsPosition()
  const format = useFormat()
  const { used, quota } = user.usage
  return (
    <TableRow data-row tabIndex={-1} className={ROW_CLASS} onClick={(event) => openRow(event, () => open(user))}>
      <TableCell className="w-full max-w-0 md:w-auto md:max-w-80">
        <div className="flex items-center gap-3">
          <Avatar name={user.displayName} id={user.id} size={28} />
          <div className="min-w-0">
            <p className="truncate text-base">{user.displayName}</p>
            {showsPosition && user.title ? <p className="truncate text-sm text-muted-foreground">{user.title}</p> : null}
            {user.email ? <p className="truncate text-sm text-muted-foreground">{user.email}</p> : <p className="truncate text-sm text-muted-foreground md:hidden">{user.username}</p>}
            {user.email && !user.emailConfirmed ? (
              <span className="flex flex-wrap items-center gap-2">
                <StatusChip label={t('admin.users.emailUnconfirmed')} tone="warning" />
                <Button variant="quiet" onClick={() => confirmAddress(user)}>
                  {t('admin.users.confirmEmail')}
                </Button>
              </span>
            ) : null}
            {user.isDisabled ? (
              <span className="md:hidden">
                <StatusChip label={t('admin.users.suspended')} signal="red" />
              </span>
            ) : null}
          </div>
        </div>
      </TableCell>
      <TableCell className="hidden text-muted-foreground md:table-cell">{user.username}</TableCell>
      {showsPosition ? (
        <TableCell className="hidden max-w-48 truncate text-muted-foreground lg:table-cell" title={user.department || undefined}>
          {user.department}
        </TableCell>
      ) : null}
      <TableCell className="hidden md:table-cell">{user.isAdmin ? <Tag strong>{t('admin.users.admin')}</Tag> : <Tag>{t('admin.users.member')}</Tag>}</TableCell>
      <TableCell className="hidden md:table-cell">
        <StatusChip label={user.isDisabled ? t('admin.users.suspended') : t('admin.users.active')} signal={user.isDisabled ? 'red' : 'green'} />
      </TableCell>
      <TableCell className="hidden w-72 md:table-cell">
        <div className="flex items-center gap-2">
          {quota ? <ProgressBar tone="meter" className="w-16 shrink-0" value={used / quota} label={t('admin.users.usageOf', { name: user.displayName })} /> : null}
          <span className="text-sm text-muted-foreground">{quota ? t('nav.storageUsedOf', { used: format.bytes(used), quota: format.bytes(quota) }) : format.bytes(used)}</span>
        </div>
      </TableCell>
      <TableCell className="hidden text-muted-foreground md:table-cell">{format.date(user.createdAt)}</TableCell>
      <ActionCell className="w-12 text-right">
        <div className={HOVER_ACTION}>
          <Menu
            align="end"
            trigger={<IconButton icon={EllipsisVerticalIcon} label={t('admin.users.actions', { name: user.displayName })} />}
            entries={[
              { id: 'open', label: t('admin.users.open'), icon: ExternalLinkIcon, onSelect: () => open(user) },
              { id: 'edit', label: t('admin.users.edit'), icon: PencilIcon, onSelect: () => onAct('edit') },
              { id: 'reset', label: t('admin.users.resetPassword'), icon: RotateCcwKeyIcon, onSelect: () => onAct('reset') },
              ...(self ? [] : [{ id: 'suspend', label: user.isDisabled ? t('admin.user.restore') : t('admin.user.suspend'), icon: user.isDisabled ? UserCheckIcon : UserXIcon, onSelect: () => toggleSuspension(user, t) }]),
              { kind: 'separator', id: 'sep' },
              { id: 'delete', label: t('admin.users.delete'), icon: Trash2Icon, danger: true, onSelect: () => onAct('delete') },
            ]}
          />
        </div>
      </ActionCell>
    </TableRow>
  )
}

export function UsersTable({ users, selfId, onAct }: { users: AdminUser[]; selfId?: number; onAct: (user: AdminUser, kind: RowAction) => void }) {
  const t = useT()
  const showsPosition = useShowsPosition()
  return (
    <Table aria-label={t('admin.users.title')}>
      <TableHeader>
        <TableRow>
          <TableHead>{t('admin.users.col.name')}</TableHead>
          <TableHead className="hidden md:table-cell">{t('admin.users.col.username')}</TableHead>
          {showsPosition ? <TableHead className="hidden lg:table-cell">{t('person.department')}</TableHead> : null}
          <TableHead className="hidden md:table-cell">{t('admin.users.col.role')}</TableHead>
          <TableHead className="hidden md:table-cell">{t('admin.users.col.status')}</TableHead>
          <TableHead className="hidden md:table-cell">{t('admin.users.col.storage')}</TableHead>
          <TableHead className="hidden md:table-cell">{t('admin.users.col.created')}</TableHead>
          <ActionHead />
        </TableRow>
      </TableHeader>
      <TableBody>
        {users.map((user) => (
          <Row key={user.id} user={user} self={user.id === selfId} onAct={(kind) => onAct(user, kind)} />
        ))}
      </TableBody>
    </Table>
  )
}
