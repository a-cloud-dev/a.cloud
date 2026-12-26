import { Head } from '@inertiajs/react'
import type { AppTokenView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { AppsView } from '@/features/account'
import { useT } from '@/i18n'

export default function Apps({ tokens }: { tokens: AppTokenView[] }) {
  const t = useT()
  return (
    <>
      <Head title={t('account.nav.apps')} />
      <AppsView tokens={tokens} />
    </>
  )
}

Apps.layout = SuiteLayout
