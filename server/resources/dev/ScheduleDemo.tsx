import { useState } from 'react'
import { SegmentedControl } from '@/ui/SegmentedControl'
import { ScheduleGrid, type ScheduleEntry, type ScheduleView } from '@/ui/ScheduleGrid'
import type { Say } from './TreeDemo'

const VIEWS: Record<'en' | 'de', ReadonlyArray<{ id: ScheduleView; label: string }>> = {
  en: [{ id: 'day', label: 'Day' }, { id: 'week', label: 'Week' }, { id: 'month', label: 'Month' }, { id: 'list', label: 'List' }],
  de: [{ id: 'day', label: 'Tag' }, { id: 'week', label: 'Woche' }, { id: 'month', label: 'Monat' }, { id: 'list', label: 'Liste' }],
}

const CROWD = ['blue', 'green', 'red', 'violet', 'orange', 'teal', 'amber', 'gray', 'indigo', 'pink'] as const

function start(isGerman: boolean): ScheduleEntry[] {
  const name = (en: string, de: string) => (isGerman ? de : en)
  return [
    { key: 'plan', title: name('Planning', 'Planung'), start: '2026-12-15T08:00:00Z', end: '2026-12-15T09:30:00Z', allDay: false, color: 'blue', state: 'firm', editable: true },
    { key: 'call', title: name('Call', 'Anruf'), start: '2026-12-15T08:30:00Z', end: '2026-12-15T09:00:00Z', allDay: false, color: 'green', state: 'tentative', editable: true },
    { key: 'fair', title: name('Trade fair', 'Messe'), start: '2026-12-16', end: '2026-12-18', allDay: true, color: 'orange', state: 'firm', editable: true },
    { key: 'asked', title: name('Not answered', 'Nicht beantwortet'), start: '2026-12-16T09:00:00Z', end: '2026-12-16T10:00:00Z', allDay: false, color: 'teal', state: 'unanswered', editable: false },
    { key: 'both', title: name('In two calendars', 'In zwei Kalendern'), start: '2026-12-16T11:00:00Z', end: '2026-12-16T12:00:00Z', allDay: false, color: 'indigo', state: 'firm', editable: true, also: ['amber', 'red'] },
    { key: 'task', title: name('Order rope', 'Seil bestellen'), start: '2026-12-16T13:00:00Z', end: '2026-12-16T13:30:00Z', allDay: false, color: 'gray', state: 'firm', editable: true, check: 'open' },
    { key: 'long', title: name('Workshop', 'Werkstatt'), start: '2026-12-18T08:00:00Z', end: '2026-12-18T14:00:00Z', allDay: false, color: 'pink', state: 'firm', editable: true },
    ...CROWD.map((color, n) => ({ key: `crowd${n}`, title: `${name('Short', 'Kurz')} ${n + 1}`, start: `2026-12-18T${n < 3 ? '09' : '12'}:00:00Z`, end: `2026-12-18T${n < 3 ? '09:15' : '13:00'}:00Z`, allDay: false, color, state: 'firm' as const, editable: true })),
    { key: 'fixed', title: name('Fixed date', 'Fester Termin'), start: '2026-12-17T10:00:00Z', end: '2026-12-17T11:00:00Z', allDay: false, color: 'violet', state: 'firm', editable: false },
  ]
}

export function ScheduleDemo({ isGerman, say }: { isGerman: boolean; say: Say }) {
  const language = isGerman ? 'de' : 'en'
  const [entries, setEntries] = useState(() => start(isGerman))
  const [view, setView] = useState<ScheduleView>('week')
  return (
    <>
      <SegmentedControl label={isGerman ? 'Plan' : 'Schedule'} value={view} items={VIEWS[language]} onChange={setView} />
      <div className="flex h-96 min-w-0 flex-col overflow-hidden">
        <ScheduleGrid
          view={view}
          date="2026-12-15"
          timeZone="Europe/Berlin"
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
