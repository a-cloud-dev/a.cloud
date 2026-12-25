import { Link } from '@inertiajs/react'
import type { SearchKind } from '@/types/api'
import { useT } from '@/i18n'
import { suggestions } from './route'

export function NoHits({ query, isIncomplete, kinds, from }: { query: string; isIncomplete: boolean; kinds: readonly SearchKind[]; from: number | null }) {
  const t = useT()
  return (
    <div className="px-3 py-6">
      <p className="text-sm font-medium">{query === '' ? t('search.page.empty') : t(isIncomplete ? 'search.page.noneYet' : 'search.page.none', { q: query })}</p>
      <ul aria-label={t('search.page.suggestions')} className="mt-3 grid gap-1 text-sm text-muted-foreground">
        {suggestions(query, kinds, from).map((entry) => (
          <li key={entry.id}>
            {entry.href === null ? (
              t(`search.page.suggest.${entry.id}`)
            ) : (
              <Link href={entry.href} className="text-foreground underline underline-offset-2">
                {t(`search.page.suggest.${entry.id}`)}
              </Link>
            )}
          </li>
        ))}
      </ul>
    </div>
  )
}
