import { useRef } from 'react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import type { MenuEntry } from '@/ui/Menu'
import { FilterChip, SearchField } from '@/ui/kit'
import { Toolbar } from '@/ui/Toolbar'
import { AUDIT_ACTIONS, AUDIT_APPS, PERIODS } from './actions'
import { actionText, appOf, exportHref, outcomeText, periodText, type Filters } from './model'
import { DownloadIcon } from 'lucide-react'

type Props = { filters: Filters; onChange: (next: Partial<Filters>) => void }

const OUTCOMES = ['ok', 'fail', 'denied'] as const

export function AuditToolbar({ filters, onChange }: Props) {
  const t = useT()
  const query = useRef<HTMLInputElement>(null)
  const person = useRef<HTMLInputElement>(null)
  const app = appOf(filters.action)
  const event = AUDIT_ACTIONS.find((action) => action === filters.action) ?? null
  const apps: MenuEntry[] = AUDIT_APPS.map((entry) => ({ id: entry.id, label: t(`audit.app.${entry.id}`), checked: entry.id === app, onSelect: () => onChange({ action: entry.prefixes }) }))
  const events: MenuEntry[] = AUDIT_ACTIONS.map((action) => ({ id: action, label: actionText(t, action), checked: action === event, onSelect: () => onChange({ action }) }))
  const outcomes: MenuEntry[] = OUTCOMES.map((outcome) => ({ id: outcome, label: t(`audit.outcome.${outcome}`), checked: outcome === filters.outcome, onSelect: () => onChange({ outcome }) }))
  const periods: MenuEntry[] = PERIODS.filter((entry) => entry.id !== 'any').map((entry) => ({ id: entry.id, label: periodText(t, entry.id), checked: entry.id === filters.period, onSelect: () => onChange({ period: entry.id }) }))
  const exportLink = (
    <Button variant="outlined" icon={DownloadIcon} href={exportHref(filters)} download>
      {t('audit.export')}
    </Button>
  )
  return (
    <Toolbar label={t('audit.title')} end={exportLink}>
      <SearchField label={t('audit.search')} placeholder={t('audit.searchPlaceholder')} defaultValue={filters.q} maxWidth={260} inputRef={query} inputProps={{ name: 'q' }} onSubmit={() => onChange({ q: query.current?.value ?? '' })} />
      <SearchField label={t('audit.who')} placeholder={t('audit.whoPlaceholder')} defaultValue={filters.actor} maxWidth={180} inputRef={person} onSubmit={() => onChange({ actor: person.current?.value ?? '' })} />
      <FilterChip label={t('audit.apps')} value={app ? t(`audit.app.${app}`) : null} entries={apps} onClear={() => onChange({ action: '' })} />
      <FilterChip label={t('audit.event.filter')} value={event ? actionText(t, event) : null} entries={events} onClear={() => onChange({ action: '' })} />
      <FilterChip label={t('audit.result')} value={OUTCOMES.find((outcome) => outcome === filters.outcome) ? outcomeText(t, filters.outcome) : null} entries={outcomes} onClear={() => onChange({ outcome: '' })} />
      <FilterChip label={t('audit.period')} value={PERIODS.some((entry) => entry.id === filters.period && entry.id !== 'any') ? periodText(t, filters.period) : null} entries={periods} onClear={() => onChange({ period: 'any' })} />
    </Toolbar>
  )
}
