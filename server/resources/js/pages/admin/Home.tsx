import { Head } from '@inertiajs/react'
import type { SystemStats } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { HomeView } from '@/features/admin'
import { useT } from '@/i18n'

export default function Home({ stats }: { stats: SystemStats }) {
  const t = useT()
  return (
    <>
      <Head title={t('app.admin')} />
      <HomeView stats={stats} />
    </>
  )
}

Home.layout = SuiteLayout
