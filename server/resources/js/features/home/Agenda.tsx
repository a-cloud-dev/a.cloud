import { usePage } from '@inertiajs/react'
import { useInstalledApps } from '@/apps/installed'
import { useLocale, useT } from '@/i18n'
import { Item, List } from '@/ui/List'
import { clockTime } from './format'
import type { AgendaEntry } from './types'

function When({ entry }: { entry: AgendaEntry }) {
  const t = useT()
  const locale = useLocale()
  const zone = usePage().props.me?.timeZone
  const time = entry.startsAt === null ? t('home.agenda.allDay') : clockTime(entry.startsAt * 1000, locale, zone)
  return <span className="text-sm whitespace-nowrap text-muted-foreground tabular-nums">{entry.isOngoing ? t('home.agenda.ongoing') : time}</span>
}

export function Agenda({ entries }: { entries: readonly AgendaEntry[] }) {
  const t = useT()
  const names = new Map(useInstalledApps().map((app) => [app.id, app.name]))
  return (
    <section aria-labelledby="home-agenda">
      <h2 id="home-agenda" className="mb-2 text-base font-semibold">
        {t('home.agenda.title')}
      </h2>
      <List plain className="-mx-3">
        {entries.map((entry, index) => (
          <Item key={`${entry.app}-${index}`} href={entry.href} leading={<When entry={entry} />} title={entry.title} description={entry.detail} meta={names.get(entry.app)} />
        ))}
      </List>
    </section>
  )
}
