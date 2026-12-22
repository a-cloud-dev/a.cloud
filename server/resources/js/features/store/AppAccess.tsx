import { router } from '@inertiajs/react'
import type { AdminAppView } from '@/types/api'
import { useT } from '@/i18n'
import { SelectField } from '@/ui/Fields'
import { SettingRow } from '@/ui/SettingRow'

export function AppAccess({ app }: { app: AdminAppView }) {
  const t = useT()
  const pick = (minZoneId: string) => router.put(`/admin/apps/${encodeURIComponent(app.card.id)}/settings`, { values: {}, minZoneId }, { preserveScroll: true })
  return (
    <SettingRow title={t('store.access')} description={t('store.accessHint')}>
      <div className="w-72 max-w-full">
        <SelectField hideLabel label={t('store.access')} value={app.minZone ?? ''} onChange={(event) => pick(event.target.value)}>
          {app.zones.map((zone) => (
            <option key={zone.id} value={zone.id}>
              {zone.label}
            </option>
          ))}
        </SelectField>
      </div>
    </SettingRow>
  )
}
