import { Head } from '@inertiajs/react'
import type { ReactNode } from 'react'
import type { AgentAppOption, AgentCallView, AgentFolderOption, AgentTokenView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { AgentsView } from '@/features/account'
import { useT } from '@/i18n'

type Props = { tokens: AgentTokenView[]; calls: AgentCallView[]; folders: AgentFolderOption[]; apps: AgentAppOption[]; endpoint: string }

export default function Agents(props: Props) {
  const t = useT()
  return (
    <>
      <Head title={t('account.nav.agents')} />
      <AgentsView {...props} />
    </>
  )
}

Agents.layout = (page: ReactNode) => <SuiteLayout>{page}</SuiteLayout>
