import { Head } from '@inertiajs/react'
import type { AuditPage, AuditSettings } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { AuditView } from '@/features/audit'
import { useT } from '@/i18n'

export default function Audit({ page, settings }: { page: AuditPage; settings: AuditSettings }) {
  const t = useT()
  return (
    <>
      <Head title={t('audit.title')} />
      <AuditView page={page} settings={settings} />
    </>
  )
}

Audit.layout = SuiteLayout
