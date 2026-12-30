import { browserLanguage, readStored, setDocumentLanguage, useStoredValue, watchStored, writeCookie, writeStored } from '@/ui/hooks/useStoredValue'
import { detectLocale, type Locale } from './detect'

export type { Locale }
export const LOCALES: readonly Locale[] = ['en', 'de']
const STORAGE_KEY = 'acloud.locale'

export function getLocale(): Locale {
  return detectLocale(readStored(STORAGE_KEY), browserLanguage())
}

export function tellServer(locale: Locale): void {
  writeCookie(STORAGE_KEY, locale)
}

export const watchLocale = watchStored

export function setLocale(next: Locale): void {
  tellServer(next)
  writeStored(STORAGE_KEY, next)
  setDocumentLanguage(next)
}

export function useStoredLocale(): Locale {
  const stored = useStoredValue(STORAGE_KEY, '')
  return detectLocale(stored || null, browserLanguage())
}
