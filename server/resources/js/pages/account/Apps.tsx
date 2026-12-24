import { Head } from '@inertiajs/react'
import type { ReactNode } from 'react'
import type { AppPasswordTarget, AppTokenView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { AppsView } from '@/features/account'
import { useT } from '@/i18n'

export default function Apps({ tokens, apps, chosen }: { tokens: AppTokenView[]; apps: AppPasswordTarget[]; chosen: string | null }) {
  const t = useT()
  return (
    <>
      <Head title={t('account.nav.apps')} />
      <AppsView tokens={tokens} apps={apps} chosen={chosen} />
    </>
  )
}

Apps.layout = (page: ReactNode) => <SuiteLayout>{page}</SuiteLayout>
