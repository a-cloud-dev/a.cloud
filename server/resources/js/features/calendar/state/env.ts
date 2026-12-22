import { createContext, useContext, useSyncExternalStore, type ReactNode } from 'react'
import type { CalendarEvent, BusyInterval, Person } from '../engine/model'
import type { CalendarTranslator } from '../messages'
import type { Formatter } from '@/ui/schedule/format'
import type { CalendarStore, StoreState } from './store'
import type { Locale } from '@/i18n'
import type { CalendarPrefs } from './prefs'

export type ContextSlots = {
  files?: (event: CalendarEvent) => ReactNode
  mail?: (event: CalendarEvent) => ReactNode
  chat?: (event: CalendarEvent) => ReactNode
}

export type CalendarEnv = {
  store: CalendarStore
  displayZone: string
  myEmail: string
  myAddresses: readonly string[]
  people: readonly Person[]
  busy: ReadonlyMap<string, readonly BusyInterval[]>
  slots: ContextSlots
  weekStart: number
  locale: Locale
  t: CalendarTranslator
  fmt: Formatter
  now: number
  isSample: boolean
  prefs: CalendarPrefs
  reloadEvents: (calendarId?: string) => void
}

export const CalendarEnvContext = createContext<CalendarEnv | null>(null)

export function useEnv(): CalendarEnv {
  const env = useContext(CalendarEnvContext)
  if (!env) throw new Error('CalendarEnvContext is missing')
  return env
}

export function useStoreState(store: CalendarStore): StoreState {
  return useSyncExternalStore(store.subscribe, store.getState, store.getState)
}
