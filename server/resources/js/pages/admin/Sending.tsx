import { Head } from '@inertiajs/react'
import type { ReactNode } from 'react'
import type { OutgoingServerView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { SendingView } from '@/features/admin'
import { useT } from '@/i18n'

export default function Sending({ server }: { server: OutgoingServerView | null }) {
  const t = useT()
  return (
    <>
      <Head title={t('admin.nav.sending')} />
      <SendingView server={server} />
    </>
  )
}

Sending.layout = (page: ReactNode) => <SuiteLayout>{page}</SuiteLayout>
