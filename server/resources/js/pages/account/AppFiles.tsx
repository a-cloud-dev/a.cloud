import { Head } from '@inertiajs/react'
import type { ReactNode } from 'react'
import type { GivenFileView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { AppFilesView } from '@/features/account'
import { useT } from '@/i18n'

export default function AppFiles({ given }: { given: GivenFileView[] }) {
  const t = useT()
  return (
    <>
      <Head title={t('account.nav.appFiles')} />
      <AppFilesView given={given} />
    </>
  )
}

AppFiles.layout = (page: ReactNode) => <SuiteLayout>{page}</SuiteLayout>
