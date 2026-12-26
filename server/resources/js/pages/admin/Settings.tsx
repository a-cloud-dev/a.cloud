import { Head } from '@inertiajs/react'
import type { InstanceSettingsView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { SettingsView } from '@/features/admin'
import { useT } from '@/i18n'

export default function Settings({ settings }: { settings: InstanceSettingsView }) {
  const t = useT()
  return (
    <>
      <Head title={t('admin.nav.settings')} />
      <SettingsView settings={settings} />
    </>
  )
}

Settings.layout = SuiteLayout
