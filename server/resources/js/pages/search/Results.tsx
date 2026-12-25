import { Head } from '@inertiajs/react'
import SuiteLayout from '@/layouts/SuiteLayout'
import { ResultsPage } from '@/features/search'
import type { SearchAnswer } from '@/types/api'
import { useT } from '@/i18n'

export default function Results({ query, answer }: { query: string; answer: SearchAnswer }) {
  const t = useT()
  return (
    <>
      <Head title={t('search.page.title')} />
      <ResultsPage query={query} answer={answer} />
    </>
  )
}

Results.layout = SuiteLayout
