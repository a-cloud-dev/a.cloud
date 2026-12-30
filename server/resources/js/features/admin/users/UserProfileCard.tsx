import type { AdminUser } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { useShowsPosition } from '@/http/useShowsPosition'
import { Avatar } from '@/ui/Avatar'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { ProgressBar } from '@/ui/ProgressBar'
import { Properties, Property, StatusChip, Tag } from '@/ui/kit'
import { PencilIcon, RotateCcwKeyIcon, Trash2Icon, UserCheckIcon, UserXIcon } from 'lucide-react'
import { toggleSuspension } from './suspension'

type Props = { user: AdminUser; self: boolean; onAct: (kind: 'edit' | 'reset' | 'delete') => void }

export function UserProfileCard({ user, self, onAct }: Props) {
  const t = useT()
  const showsPosition = useShowsPosition()
  const format = useFormat()
  const { used, trashed, quota } = user.usage
  return (
    <Card title={t('admin.user.profile')} description={t('admin.user.profileLead')}>
      <div className="flex items-center gap-3">
        <Avatar name={user.displayName} id={user.id} size={40} />
        <div className="min-w-0">
          <p className="truncate text-base font-medium">{user.displayName}</p>
          <p className="truncate text-sm text-muted-foreground">{user.username}</p>
        </div>
      </div>
      <Properties label={t('admin.user.profile')}>
        <Property label={t('admin.user.role')}>{user.isAdmin ? <Tag strong>{t('admin.users.admin')}</Tag> : <Tag>{t('admin.users.member')}</Tag>}</Property>
        <Property label={t('admin.user.status')}>
          <StatusChip label={user.isDisabled ? t('admin.users.suspended') : t('admin.users.active')} signal={user.isDisabled ? 'red' : 'green'} />
        </Property>
        <Property label={t('admin.user.email')}>{user.email ?? <span className="text-muted-foreground">{t('admin.user.noEmail')}</span>}</Property>
        {showsPosition && user.title ? <Property label={t('person.title')}>{user.title}</Property> : null}
        {showsPosition && user.department ? <Property label={t('person.department')}>{user.department}</Property> : null}
        <Property label={t('admin.user.created')}>{format.date(user.createdAt)}</Property>
        <Property label={t('admin.user.storage')}>
          <span className="flex items-center gap-2">
            {quota ? <ProgressBar tone="meter" className="w-24 shrink-0" value={used / quota} label={t('admin.users.usageOf', { name: user.displayName })} /> : null}
            <span className="text-muted-foreground">{quota ? t('nav.storageUsedOf', { used: format.bytes(used), quota: format.bytes(quota) }) : format.bytes(used)}</span>
          </span>
        </Property>
        {trashed > 0 ? (
          <Property label="">
            <span className="text-muted-foreground">{t('admin.user.trash', { size: format.bytes(trashed) })}</span>
          </Property>
        ) : null}
      </Properties>
      <div className="flex flex-wrap gap-2">
        <Button variant="outlined" icon={PencilIcon} onClick={() => onAct('edit')}>
          {t('admin.user.edit')}
        </Button>
        <Button variant="outlined" icon={RotateCcwKeyIcon} onClick={() => onAct('reset')}>
          {t('admin.users.resetPassword')}
        </Button>
        {self ? null : (
          <>
            <Button variant="outlined" icon={user.isDisabled ? UserCheckIcon : UserXIcon} onClick={() => toggleSuspension(user, t)}>
              {user.isDisabled ? t('admin.user.restore') : t('admin.user.suspend')}
            </Button>
            <Button variant="danger" icon={Trash2Icon} onClick={() => onAct('delete')}>
              {t('admin.users.delete')}
            </Button>
          </>
        )}
      </div>
    </Card>
  )
}
