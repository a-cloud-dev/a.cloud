import { Head } from '@inertiajs/react'
import SuiteLayout from '@/layouts/SuiteLayout'
import { SecurityView } from '@/features/account'
import type { SecurityOverview } from '@/types/api'
import { useT } from '@/i18n'

export default function Security({ security }: { security: SecurityOverview }) {
  const t = useT()
  return (
    <>
      <Head title={t('app.account')} />
      <SecurityView security={security} />
    </>
  )
}

Security.layout = SuiteLayout
