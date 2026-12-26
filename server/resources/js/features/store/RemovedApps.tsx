import { router } from '@inertiajs/react'
import { useState } from 'react'
import type { AdminRemovedAppView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { Section } from '@/ui/Section'
import { SettingRow } from '@/ui/SettingRow'

function RemovedApp({ app }: { app: AdminRemovedAppView }) {
  const t = useT()
  const format = useFormat()
  const [asking, setAsking] = useState(false)
  const remove = () => router.delete(`/admin/apps/${encodeURIComponent(app.id)}/data`, { preserveScroll: true, onFinish: () => setAsking(false) })
  return (
    <SettingRow title={`${app.name}, ${format.bytes(app.size)}, ${t('store.removed.on', { date: format.dateTime(app.removedAt) })}`}>
      <Button variant="text" aria-label={`${t('store.removed.delete')}: ${app.name}`} onClick={() => setAsking(true)}>
        {t('store.removed.delete')}
      </Button>
      {asking ? <ConfirmDialog title={t('store.removed.title', { name: app.name })} description={t('store.remove.forever', { name: app.name })} confirmLabel={t('store.removed.confirm', { name: app.name })} cancelLabel={t('store.keys.cancel')} onConfirm={remove} onCancel={() => setAsking(false)} /> : null}
    </SettingRow>
  )
}

export function RemovedApps({ apps }: { apps: readonly AdminRemovedAppView[] }) {
  const t = useT()
  if (apps.length === 0) return null
  return (
    <Section title={t('store.removed.heading')}>
      {apps.map((app) => (
        <RemovedApp key={app.id} app={app} />
      ))}
    </Section>
  )
}
