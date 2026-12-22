import { use, useReducer, useState } from 'react'
import { usePage } from '@inertiajs/react'
import type { CalendarSettings, CalendarView } from '@/types/api'
import { calendarsApi } from './data/calendars'
import { httpCalendarPort } from './data/httpPort'
import { loadRange } from './data/loadRange'
import { ensureTemporal } from '@/ui/schedule/temporal'
import { useLoadOnChange } from '@/ui/hooks/useLoadOnChange'
import { CalendarStore } from './state/store'
import { CalendarPage } from './views/CalendarPage'
import { birthdayCalendar, loadBirthdays } from './data/birthdays'
import { calendarTranslator } from './messages'
import { useLocale } from '@/i18n'
import { loadBusy, loadDirectory, workingHoursOf } from './data/people'
import type { BusyInterval, Person } from './engine/model'
import { prefsOf } from './state/prefs'
import { VIEW_ORDER, type ViewKind } from './state/range'
import { useDebouncedCallback } from '@/ui/hooks/useDebouncedCallback'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'

const ready = ensureTemporal()

function zoneOfBrowser(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone
}

const ZONES = typeof Intl.supportedValuesOf === 'function' ? Intl.supportedValuesOf('timeZone') : []

type Shared = { reloadKey: number; directory: Person[]; busy: ReadonlyMap<string, readonly BusyInterval[]> }
type SharedChange = Partial<Shared> | { addPeople: Person[] }
function mergeShared(state: Shared, change: SharedChange): Shared {
  if (!('addPeople' in change)) return { ...state, ...change }
  const known = new Set(state.directory.map((person) => person.id))
  return { ...state, directory: [...state.directory, ...change.addPeople.filter((person) => !known.has(person.id))] }
}

export function CalendarApp({ calendars, settings }: { calendars: CalendarView[]; settings: CalendarSettings }) {
  const phone = useIsPhone()
  const [shared, patch] = useReducer(mergeShared, { reloadKey: 0, directory: [], busy: new Map() })
  const { reloadKey, directory, busy } = shared
  const setDirectory = (found: Person[]) => patch({ addPeople: found })
  const setBusy = (found: ReadonlyMap<string, readonly BusyInterval[]>) => patch({ busy: found })
  use(ready)
  const me = usePage().props.me
  const locale = useLocale()
  const t = calendarTranslator(locale)
  const [store] = useState(() => new CalendarStore([], [birthdayCalendar(t('cal.birthdays'))], httpCalendarPort))
  useLoadOnChange(calendars.map((calendar) => calendar.id).join(','), () => {
    if (calendars.length > 0) store.setCalendars(calendars)
    else void calendarsApi.list().then((listed) => store.setCalendars(listed))
  })
  const zone = zoneOfBrowser()
  const myName = me?.username ?? ''
  useLoadOnChange(myName, () => void loadDirectory(zone, myName).then(setDirectory, () => setDirectory([])))
  const searchPeople = useDebouncedCallback((query: string) => void loadDirectory(zone, myName, query).then(setDirectory, () => undefined), 250)
  const mine: Person = { id: 'me', name: me?.displayName ?? myName, email: me?.email ?? myName, timeZone: zone, workingHours: workingHoursOf(settings.workDays, settings.workStart, settings.workEnd), hue: 0 }
  return (
    <CalendarPage
      store={store}
      displayZone={zone}
      myEmail={me?.email ?? me?.username ?? ''}
      myAddresses={[me?.email, me?.username].filter((address): address is string => typeof address === 'string' && address !== '')}
      people={directory.length > 0 ? [mine, ...directory] : []}
      busy={busy}
      onSearchPeople={searchPeople}
      onBusy={(ids, fromMs, toMs) => void loadBusy(ids, fromMs, toMs).then(setBusy, () => setBusy(new Map()))}
      slots={{}}
      weekStart={settings.weekStart}
      settings={settings}
      prefs={prefsOf(settings)}
      reloadKey={reloadKey}
      onReload={() => patch({ reloadKey: reloadKey + 1 })}
      initialView={phone ? 'day' : VIEW_ORDER.find((view): view is ViewKind => view === settings.defaultView)}
      isSample={false}
      zones={ZONES}
      onRange={(range) => {
        const ids = store.getState().calendars.filter((calendar) => !calendar.virtual).map((calendar) => calendar.id)
        void loadRange(range.fromMs, range.toMs, ids).then((events) => store.mergeEvents(events))
        void loadBirthdays(range.fromMs, range.toMs, t('cal.birthdays.open')).then((events) => store.mergeEvents(events), () => undefined)
      }}
    />
  )
}
