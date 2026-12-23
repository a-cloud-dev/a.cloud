import { useState } from 'react'
import { SegmentedControl } from '@/ui/SegmentedControl'
import { ScheduleGrid, type ScheduleEntry, type ScheduleLabels, type ScheduleView } from '@/ui/ScheduleGrid'
import type { Say } from './TreeDemo'

const LABELS: Record<'en' | 'de', ScheduleLabels> = {
  en: { grid: 'Schedule, {range}', cell: '{day}, {count} entries', week: 'Week {n}', allDay: 'All day', more: '{n} more', untitled: '(No title)', list: 'List', empty: 'Nothing planned', emptyDay: 'Nothing on this day', clocksForward: 'Clocks go forward', clocksBack: 'Clocks go back', shortDay: 'Short day', longDay: 'Long day', earlier: 'Frühere Tage', later: 'Spätere Tage' },
  de: { grid: 'Plan, {range}', cell: '{day}, {count} Einträge', week: 'KW {n}', allDay: 'Ganztägig', more: '{n} weitere', untitled: '(Ohne Titel)', list: 'Liste', empty: 'Nichts geplant', emptyDay: 'Nichts an diesem Tag', clocksForward: 'Uhr wird vorgestellt', clocksBack: 'Uhr wird zurückgestellt', shortDay: 'Kurzer Tag', longDay: 'Langer Tag', earlier: 'Frühere Tage', later: 'Spätere Tage' },
}

const VIEWS: Record<'en' | 'de', ReadonlyArray<{ id: ScheduleView; label: string }>> = {
  en: [{ id: 'day', label: 'Day' }, { id: 'week', label: 'Week' }, { id: 'month', label: 'Month' }, { id: 'list', label: 'List' }],
  de: [{ id: 'day', label: 'Tag' }, { id: 'week', label: 'Woche' }, { id: 'month', label: 'Monat' }, { id: 'list', label: 'Liste' }],
}

function start(isGerman: boolean): ScheduleEntry[] {
  const name = (en: string, de: string) => (isGerman ? de : en)
  return [
    { key: 'plan', title: name('Planning', 'Planung'), start: '2026-12-15T08:00:00Z', end: '2026-12-15T09:30:00Z', allDay: false, color: 'blue', state: 'firm', editable: true },
    { key: 'call', title: name('Call', 'Anruf'), start: '2026-12-15T08:30:00Z', end: '2026-12-15T09:00:00Z', allDay: false, color: 'green', state: 'tentative', editable: true },
    { key: 'fair', title: name('Trade fair', 'Messe'), start: '2026-12-16', end: '2026-12-18', allDay: true, color: 'orange', state: 'firm', editable: true },
    { key: 'fixed', title: name('Fixed date', 'Fester Termin'), start: '2026-12-17T10:00:00Z', end: '2026-12-17T11:00:00Z', allDay: false, color: 'violet', state: 'firm', editable: false },
  ]
}

export function ScheduleDemo({ isGerman, say }: { isGerman: boolean; say: Say }) {
  const language = isGerman ? 'de' : 'en'
  const [entries, setEntries] = useState(() => start(isGerman))
  const [view, setView] = useState<ScheduleView>('week')
  return (
    <>
      <SegmentedControl label={LABELS[language].grid.split(',')[0] ?? ''} value={view} items={VIEWS[language]} onChange={setView} />
      <div className="flex h-96 min-w-0 flex-col overflow-hidden">
        <ScheduleGrid
          view={view}
          date="2026-12-15"
          timeZone="Europe/Berlin"
          locale={isGerman ? 'de-DE' : 'en-GB'}
          labels={LABELS[language]}
          entries={entries}
          onOpen={(key) => say('open', key)}
          onCreate={(span) => say('create', span)}
          onChange={(key, span) => {
            say('change', { key, ...span })
            setEntries((now) => now.map((entry) => (entry.key === key ? { ...entry, ...span } : entry)))
          }}
        />
      </div>
    </>
  )
}
