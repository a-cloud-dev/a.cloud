import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { GroupView } from '@/types/api'
import { useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { Button, IconButton } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Empty } from '@/ui/Empty'
import { Icon } from '@/ui/Icon'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { Item, List } from '@/ui/List'
import { NameField } from '@/ui/NameField'
import { Page } from '@/ui/Page'
import { Toolbar } from '@/ui/Toolbar'
import { SignalIcon } from '@/ui/kit'
import { closes } from '@/ui/closes'
import { Trash2Icon, UserPlusIcon, UsersRoundIcon } from 'lucide-react'

export function GroupsView({ groups }: { groups: GroupView[] }) {
  const t = useT()
  const [creating, setCreating] = useState(false)
  const [removing, setRemoving] = useState<GroupView | null>(null)
  const create = (name: string) =>
    new Promise<string | null>((resolve) => {
      router.post('/admin/groups', { name }, {
        preserveScroll: true,
        preserveState: true,
        onSuccess: () => {
          setCreating(false)
          resolve(null)
        },
        onError: (errors) => resolve(serverError(t, errors.name) ?? t('error.generic')),
      })
    })
  const add = (
    <Button variant="filled" icon={UserPlusIcon} onClick={() => setCreating(true)}>
      {t('admin.groups.add')}
    </Button>
  )
  return (
    <Page title={t('admin.groups.title')} lead={t('admin.groups.lead')}>
      <Toolbar label={t('admin.groups.title')} end={add}>
        <span className="text-sm text-muted-foreground">{t.plural('admin.groups.count', groups.length)}</span>
      </Toolbar>
      {creating ? (
        <Card>
          <NameField
            creates
            label={t('admin.groups.name')}
            placeholder={t('admin.groups.name')}
            icon={UsersRoundIcon}
            saveLabel={t('admin.groups.create')}
            cancelLabel={t('common.cancel')}
            onCancel={() => setCreating(false)}
            onSave={create}
          />
        </Card>
      ) : null}
      {groups.length === 0 ? (
        <Empty layout="note" title={t('admin.groups.empty.title')} action={add}>
          {t('admin.groups.empty.body')}
        </Empty>
      ) : (
        <List label={t('admin.groups.title')}>
          {groups.map((group) => (
            <Item
              key={group.id}
              href={`/admin/groups/${group.id}`}
              leading={
                <SignalIcon signal="indigo">
                  <Icon icon={UsersRoundIcon} size={16} />
                </SignalIcon>
              }
              title={group.name}
              meta={t.plural('share.members', group.memberCount)}
              actions={<IconButton icon={Trash2Icon} label={t('admin.groups.delete', { name: group.name })} onClick={() => setRemoving(group)} />}
              below={
                removing?.id === group.id ? (
                  <InlineConfirm
                    title={t('admin.groups.deleteTitle', { name: group.name })}
                    description={t('admin.groups.deleteBody')}
                    confirmLabel={t('admin.users.delete')}
                    cancelLabel={t('common.cancel')}
                    onCancel={() => setRemoving(null)}
                    onConfirm={() => router.delete(`/admin/groups/${group.id}`, { preserveScroll: true, onSuccess: () => setRemoving(closes(removing)) })}
                  />
                ) : null
              }
            />
          ))}
        </List>
      )}
    </Page>
  )
}
