import { usePage } from '@inertiajs/react'
import { useLocale, useT } from '@/i18n'
import { Page } from '@/ui/Page'
import { useMinuteClock } from '@/ui/hooks/useMinuteClock'
import { AdminNotes } from './AdminNotes'
import { AppsRow } from './AppsRow'
import { Continue } from './Continue'
import { longDate } from './format'
import { greetingOf } from './Greeting'
import { Onboarding } from './Onboarding'
import { Waiting } from './Waiting'
import type { HomeView } from './types'

export function HomePage({ home }: { home: HomeView }) {
  const t = useT()
  const locale = useLocale()
  const me = usePage().props.me
  const now = useMinuteClock()
  const waiting = home.waiting ?? []
  const recent = home.recent ?? []
  const empty = waiting.length === 0 && recent.length === 0
  return (
    <Page title={greetingOf(t, me?.displayName ?? '', now)} lead={longDate(now, locale)}>
      {home.notes && home.notes.length > 0 ? <AdminNotes notes={home.notes} /> : null}
      {empty ? (
        <Onboarding />
      ) : (
        <>
          {waiting.length > 0 ? (
            <div className="mb-8">
              <Waiting items={waiting} />
            </div>
          ) : null}
          {recent.length > 0 ? (
            <div className="mb-8">
              <Continue entries={recent} />
            </div>
          ) : null}
        </>
      )}
      <div className={empty ? 'mt-12' : undefined}>
        <AppsRow />
      </div>
    </Page>
  )
}
