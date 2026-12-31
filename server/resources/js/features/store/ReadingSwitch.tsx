import { router } from '@inertiajs/react'
import { useState } from 'react'
import type { AdminReadingView } from '@/types/api'
import { kindWords } from '@/i18n/readingKinds'
import { useT } from '@/i18n'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { Switch } from '@/ui/Fields'
import { SettingRow } from '@/ui/SettingRow'

type Props = { id: string; app: string; reading: AdminReadingView; readOnly?: boolean }

export function ReadingSwitch({ id, app, reading, readOnly = false }: Props) {
  const t = useT()
  const [isAsking, setAsking] = useState(false)
  const title = t('store.reading.title', { kinds: kindWords(t, reading.kinds) })
  const set = (allowed: boolean) => router.put(`/admin/apps/${encodeURIComponent(id)}/reading`, { allowed }, { preserveScroll: true })
  return (
    <>
      <SettingRow title={title} description={t('store.reading.people', { count: reading.people })}>
        {readOnly ? <p className="text-sm">{t(reading.isAllowed ? 'store.managed.yes' : 'store.managed.no')}</p> : <Switch label={title} checked={reading.isAllowed} onChange={(allowed) => (allowed ? set(true) : setAsking(true))} />}
      </SettingRow>
      {isAsking ? (
        <ConfirmDialog
          title={t('store.reading.offTitle')}
          description={t('store.reading.offBody', { name: app, count: reading.people })}
          confirmLabel={t('store.reading.off')}
          onCancel={() => setAsking(false)}
          onConfirm={() => {
            setAsking(false)
            set(false)
          }}
        />
      ) : null}
    </>
  )
}
