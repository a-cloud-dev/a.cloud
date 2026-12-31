import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { ManagerView, RunningSet } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { Item } from '@/ui/List'

export function RunningSets({ manager }: { manager: ManagerView }) {
  const t = useT()
  const format = useFormat()
  const [chosen, setChosen] = useState<RunningSet | null>(null)
  const close = () => setChosen(null)
  const end = ({ set }: RunningSet) => router.delete(`/admin/managers/${manager.id}/runs/${encodeURIComponent(set)}`, { preserveScroll: true, onFinish: close })
  return (
    <>
      {manager.running.map((one) => (
        <Item key={one.set} title={t('admin.managers.running', { set: one.set })} description={t('admin.managers.runningSince', { when: format.dateTime(one.since) })} wrap trailing={<Button onClick={() => setChosen(one)}>{t('admin.managers.endRun')}</Button>} />
      ))}
      {chosen === null ? null : <ConfirmDialog title={t('admin.managers.endRunTitle', { set: chosen.set })} description={t('admin.managers.endRunBody')} confirmLabel={t('admin.managers.endRun')} onConfirm={() => end(chosen)} onCancel={close} />}
    </>
  )
}
