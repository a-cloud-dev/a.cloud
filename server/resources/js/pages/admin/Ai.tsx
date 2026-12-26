import { Head } from '@inertiajs/react'
import type { AiSettingsView as AiSettingsProps } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { AiSettingsView } from '@/features/admin'
import { useT } from '@/i18n'

export default function Ai({ settings }: { settings: AiSettingsProps }) {
  const t = useT()
  return (
    <>
      <Head title={t('admin.nav.ai')} />
      <AiSettingsView settings={settings} />
    </>
  )
}

Ai.layout = SuiteLayout
