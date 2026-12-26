import { Link } from '@inertiajs/react'
import type { SearchFacets, SearchKind } from '@/types/api'
import { useT } from '@/i18n'
import { useNow } from '@/ui/hooks/useNow'
import { KIND_LABEL } from './kinds'
import { resultsHref, sinceSeconds, withPerson, withoutPerson } from './route'

type Props = { facets: SearchFacets; kinds: readonly SearchKind[]; query: string; from: number | null }

const rowClass = 'flex h-row items-center justify-between gap-2 rounded-sm px-2 text-sm text-foreground no-underline outline-none hover:bg-sidebar focus-visible:bg-accent aria-[current=true]:bg-selected'

function Heading({ children }: { children: string }) {
  return <h2 className="px-2 pb-1 text-xs font-medium text-muted-foreground">{children}</h2>
}

export function Facets({ facets, kinds, query, from }: Props) {
  const t = useT()
  const now = useNow()
  const dateLabel = (label: string) => (label === 'day' || label === 'week' || label === 'month' || label === 'year' ? t(`search.page.date.${label}`) : label)
  return (
    <aside aria-label={t('search.page.filters')} className="flex w-full shrink-0 flex-col gap-4 md:w-56">
      <section aria-label={t('search.page.types')}>
        <Heading>{t('search.page.types')}</Heading>
        <Link href={resultsHref(query, { from })} aria-current={kinds.length === 0 ? 'true' : undefined} className={rowClass}>
          {t('search.page.all')}
        </Link>
        {facets.kinds.map((entry) => (
          <Link key={entry.kind} href={resultsHref(query, { kinds: [entry.kind], from })} aria-current={kinds.includes(entry.kind) ? 'true' : undefined} className={rowClass}>
            <span className="truncate">{t(KIND_LABEL[entry.kind])}</span>
            <span className="text-xs text-muted-foreground tabular-nums">{entry.count}</span>
          </Link>
        ))}
      </section>
      {facets.people.length > 0 ? (
        <section aria-label={t('search.page.people')}>
          <Heading>{t('search.page.people')}</Heading>
          {facets.people.map((person) => {
            const active = query.includes(`von:"${person.name}"`)
            return (
              <Link key={person.id} href={resultsHref(active ? withoutPerson(query, person.name) : withPerson(query, person.name), { kinds, from })} aria-current={active ? 'true' : undefined} className={rowClass}>
                <span className="truncate">{person.name}</span>
                <span className="text-xs text-muted-foreground tabular-nums">{person.count}</span>
              </Link>
            )
          })}
        </section>
      ) : null}
      {facets.dates.length > 0 ? (
        <section aria-label={t('search.page.dates')}>
          <Heading>{t('search.page.dates')}</Heading>
          {facets.dates.map((date) => {
            const since = sinceSeconds(date.label, now)
            const active = since !== null && from !== null && Math.abs(from - since) < 3_600
            return (
              <Link key={date.label} href={resultsHref(query, { kinds, from: active ? null : since })} aria-current={active ? 'true' : undefined} className={rowClass}>
                <span className="truncate">{dateLabel(date.label)}</span>
                <span className="text-xs text-muted-foreground tabular-nums">{date.count}</span>
              </Link>
            )
          })}
        </section>
      ) : null}
    </aside>
  )
}
