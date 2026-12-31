import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { StopLeftBehind } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { Item, List } from '@/ui/List'

export function StopsLeftBehind({ stops }: { stops: readonly StopLeftBehind[] }) {
  const t = useT()
  const format = useFormat()
  const [chosen, setChosen] = useState<StopLeftBehind | null>(null)
  const close = () => setChosen(null)
  const handBack = () => router.delete(`/admin/apps/${chosen?.app}/emergency`, { preserveScroll: true, onFinish: close })
  return (
    <Card title={t('admin.managers.stops')} description={t('admin.managers.stopsLead')}>
      <List label={t('admin.managers.stops')}>
        {stops.map((one) => {
          const { app, name, stop } = one
          const told = t('admin.managers.stoppedBy', { by: stop.by ?? t('admin.managers.stoppedBySomeone'), day: format.date(stop.at), why: stop.why })
          const taken = stop.isWholeApp ? null : t('admin.managers.takenAway', { what: stop.what })
          return <Item key={app} title={name} description={[told, taken].filter(Boolean).join(' · ')} wrap trailing={<Button onClick={() => setChosen(one)}>{t('admin.managers.handBack')}</Button>} />
        })}
      </List>
      {chosen === null ? null : <ConfirmDialog title={t('admin.managers.handBackTitle', { app: chosen.name })} description={t('admin.managers.handBackBody')} confirmLabel={t('admin.managers.handBack')} danger={false} onConfirm={handBack} onCancel={close} />}
    </Card>
  )
}
