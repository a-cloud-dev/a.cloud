import { router } from '@inertiajs/react'
import type { EndedManagement, ManagedKind } from '@/types/api'
import { useFormat, useT, type MessageKey } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Item, List } from '@/ui/List'

const KINDS: Readonly<Record<ManagedKind, { path: string; title: MessageKey | null }>> = {
  app: { path: 'apps', title: null },
  source: { path: 'store/registries', title: 'admin.managers.endedSource' },
  pool: { path: 'pools', title: 'admin.managers.endedPool' },
}

const pathOf = ({ id, kind }: EndedManagement) => `/admin/${KINDS[kind].path}/${encodeURIComponent(id)}/management`

export function EndedManagements({ ended }: { ended: readonly EndedManagement[] }) {
  const t = useT()
  const format = useFormat()
  const titleOf = ({ kind, name }: EndedManagement) => {
    const { title } = KINDS[kind]
    return title === null ? name : t(title, { name })
  }
  const allow = (one: EndedManagement) => router.put(pathOf(one), { manager: one.manager }, { preserveScroll: true })
  return (
    <Card title={t('admin.managers.ended')} description={t('admin.managers.endedLead')}>
      <List label={t('admin.managers.ended')}>
        {ended.map((one) => (
          <Item
            key={`${pathOf(one)} ${one.manager}`}
            title={titleOf(one)}
            description={t('admin.managers.endedOn', { manager: one.manager, day: format.date(one.at) })}
            wrap
            trailing={<Button onClick={() => allow(one)}>{t('admin.managers.allowAgain')}</Button>}
          />
        ))}
      </List>
    </Card>
  )
}
