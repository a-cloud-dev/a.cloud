import type { AdminSettingView } from '@/types/api'
import { useT, type Translator } from '@/i18n'
import { Properties, Property } from '@/ui/kit/Properties'

function shown(t: Translator, { kind, value, choices }: AdminSettingView): string {
  if (kind === 'switch') return t(value === true ? 'store.managed.yes' : 'store.managed.no')
  if (value === null || value === '') return t('store.managed.notSet')
  return choices.find((choice) => choice.value === value)?.label ?? String(value)
}

export function ManagedSettings({ settings }: { settings: readonly AdminSettingView[] }) {
  const t = useT()
  return (
    <Properties label={t('store.settings')} fits>
      {settings.map((setting) => (
        <Property key={setting.name} label={setting.label}>
          <span className="wrap-anywhere">{shown(t, setting)}</span>
        </Property>
      ))}
    </Properties>
  )
}
