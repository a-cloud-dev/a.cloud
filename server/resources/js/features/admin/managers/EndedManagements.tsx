import { router } from '@inertiajs/react'
import type { EndedManagement } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Item, List } from '@/ui/List'

const pathOf = ({ id, isSource }: EndedManagement) => `/admin/${isSource ? 'store/registries' : 'apps'}/${encodeURIComponent(id)}/management`

export function EndedManagements({ ended }: { ended: readonly EndedManagement[] }) {
  const t = useT()
  const format = useFormat()
  const allow = (one: EndedManagement) => router.put(pathOf(one), { manager: one.manager }, { preserveScroll: true })
  return (
    <Card title={t('admin.managers.ended')} description={t('admin.managers.endedLead')}>
      <List label={t('admin.managers.ended')}>
        {ended.map((one) => (
          <Item
            key={`${pathOf(one)} ${one.manager}`}
            title={one.isSource ? t('admin.managers.endedSource', { name: one.name }) : one.name}
            description={t('admin.managers.endedOn', { manager: one.manager, day: format.date(one.at) })}
            wrap
            trailing={<Button onClick={() => allow(one)}>{t('admin.managers.allowAgain')}</Button>}
          />
        ))}
      </List>
    </Card>
  )
}
