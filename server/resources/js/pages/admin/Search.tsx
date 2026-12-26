import { Head } from '@inertiajs/react'
import type { SearchSettings } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { SearchView } from '@/features/admin'
import { useT } from '@/i18n'

export default function Search({ settings }: { settings: SearchSettings }) {
  const t = useT()
  return (
    <>
      <Head title={t('admin.nav.search')} />
      <SearchView settings={settings} />
    </>
  )
}

Search.layout = SuiteLayout
