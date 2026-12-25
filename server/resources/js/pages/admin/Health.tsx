import { Head } from '@inertiajs/react'
import type { HealthCheckView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { HealthView } from '@/features/admin'
import { useT } from '@/i18n'

export default function Health({ checks }: { checks: HealthCheckView[] }) {
  const t = useT()
  return (
    <>
      <Head title={t('admin.nav.health')} />
      <HealthView checks={checks} />
    </>
  )
}

Health.layout = SuiteLayout
