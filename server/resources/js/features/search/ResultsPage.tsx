import type { SearchAnswer } from '@/types/api'
import { usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Disclosure } from '@/ui/Disclosure'
import { Page } from '@/ui/Page'
import { moveFocus } from '@/ui/focus'
import { useKeyMap } from '@/ui/hotkeys'
import { vertical } from '@/ui/keys'
import { Facets } from './Facets'
import { HitRow } from './HitRow'
import { Incomplete } from './Incomplete'
import { NoHits } from './NoHits'
import { QueryField } from './QueryField'
import { cursorOf, fromOf, isLonger, kindsOf, resultsHref } from './route'

export function ResultsPage({ query, answer }: { query: string; answer: SearchAnswer }) {
  const t = useT()
  const { url } = usePage()
  const kinds = kindsOf(url)
  const cursor = cursorOf(url)
  const from = fromOf(url)
  const longer = isLonger(url)
  useKeyMap({ j: () => moveFocus('[data-hit]', 1), k: () => moveFocus('[data-hit]', -1) })
  const hits = answer.groups.flatMap((group) => group.hits)
  const total = answer.groups.reduce((sum, group) => sum + group.total, 0)
  return (
    <Page title={t('search.page.title')} lead={query === '' ? undefined : t('search.page.count', { count: total, ms: answer.tookMs })} actions={<QueryField key={query} query={query} kinds={kinds} />}>
      {answer.parsed.length > 0 ? (
        <ul aria-label={t('search.page.parsed')} className="mb-3 flex flex-wrap gap-1">
          {answer.parsed.map((chip) => (
            <li key={`${chip.operator}:${chip.value}`} className="rounded-sm border border-border px-1.5 text-xs text-muted-foreground">
              {chip.operator}: {chip.value}
            </li>
          ))}
        </ul>
      ) : null}
      <div className="flex flex-col gap-6 md:flex-row">
        <div className="md:hidden">
          <Disclosure title={t('search.page.filters')}>
            <Facets facets={answer.facets} kinds={kinds} query={query} from={from} />
          </Disclosure>
        </div>
        <div className="hidden md:block">
          <Facets facets={answer.facets} kinds={kinds} query={query} from={from} />
        </div>
        <section aria-label={t('search.page.results')} className="min-w-0 flex-1">
          <Incomplete answer={answer} state={longer ? 'long' : 'short'} longer={{ href: resultsHref(query, { kinds, from, cursor, longer: true }) }} />
          {hits.length === 0 ? (
            <NoHits query={query} isIncomplete={answer.late.length > 0} kinds={kinds} from={from} />
          ) : (
            <ul
              className="divide-y divide-border border-y border-border"
              onKeyDown={(event) => {
                const step = vertical(event.key)
                if (step === 0) return
                event.preventDefault()
                moveFocus('[data-hit]', step)
              }}
            >
              {hits.map((hit) => (
                <HitRow key={`${hit.kind}:${hit.id}`} hit={hit} />
              ))}
            </ul>
          )}
          <div className="mt-3 flex items-center gap-2">
            {cursor !== null ? (
              <Button variant="outlined" compact href={resultsHref(query, { kinds, from, longer })}>
                {t('search.page.first')}
              </Button>
            ) : null}
            {answer.nextCursor !== null ? (
              <Button variant="outlined" compact href={resultsHref(query, { kinds, from, cursor: answer.nextCursor, longer })}>
                {t('common.next')}
              </Button>
            ) : null}
            {answer.semantic ? <span className="text-xs text-muted-foreground">{t('search.page.semantic')}</span> : null}
          </div>
        </section>
      </div>
    </Page>
  )
}
