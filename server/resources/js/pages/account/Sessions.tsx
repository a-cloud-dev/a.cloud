import { Head } from '@inertiajs/react'
import type { ConnectedAppView, SessionView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { SessionsView } from '@/features/sessions'
import { useT } from '@/i18n'

export default function Sessions({ sessions, apps }: { sessions: SessionView[]; apps: ConnectedAppView[] }) {
  const t = useT()
  return (
    <>
      <Head title={t('sessions.title')} />
      <SessionsView sessions={sessions} apps={apps} />
    </>
  )
}

Sessions.layout = SuiteLayout
