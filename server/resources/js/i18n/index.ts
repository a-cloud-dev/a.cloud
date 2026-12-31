import { useSyncExternalStore } from 'react'
import { createStore, useStore } from '@/store'
import type { MessageKey, PluralKey } from './messages'
import { formatterFor, type Formatter } from './format'
import { getLocale, setLocale as storeLocale, useStoredLocale, type Locale } from './locale'

export { LOCALES, type Locale } from './locale'
export type { MessageKey, PluralKey } from './messages'
export type { Formatter } from './format'
export { toApiTime, toDate } from './format'

type Params = Record<string, string | number>
type Catalogue = Partial<Record<MessageKey, string>>
export type Part = 'base' | 'account' | 'administration' | 'details' | 'home' | 'assistant' | 'drawings' | 'finding' | 'managers' | 'results' | 'engine' | 'health' | 'permissions' | 'richtext' | 'store' | 'trail' | 'trouble'

const PARTS: Record<Locale, Record<Part, () => Promise<Catalogue>>> = {
  en: {
    base: () => import('./en/base').then((m) => m.en),
    account: () => import('./en/account').then((m) => m.en),
    administration: () => import('./en/administration').then((m) => m.en),
    details: () => import('./en/details').then((m) => m.en),
    home: () => import('./en/home').then((m) => m.en),
    assistant: () => import('./en/assistant').then((m) => m.en),
    drawings: () => import('./en/drawings').then((m) => m.en),
    finding: () => import('./en/finding').then((m) => m.en),
    managers: () => import('./en/managers').then((m) => m.en),
    results: () => import('./en/results').then((m) => m.en),
    engine: () => import('./en/engine').then((m) => m.en),
    health: () => import('./en/health').then((m) => m.en),
    permissions: () => import('./en/permissions').then((m) => m.en),
    richtext: () => import('./en/richtext').then((m) => m.en),
    store: () => import('./en/store').then((m) => m.en),
    trail: () => import('./en/trail').then((m) => m.en),
    trouble: () => import('./en/trouble').then((m) => m.en),
  },
  de: {
    base: () => import('./de/base').then((m) => m.de),
    account: () => import('./de/account').then((m) => m.de),
    administration: () => import('./de/administration').then((m) => m.de),
    details: () => import('./de/details').then((m) => m.de),
    home: () => import('./de/home').then((m) => m.de),
    assistant: () => import('./de/assistant').then((m) => m.de),
    drawings: () => import('./de/drawings').then((m) => m.de),
    finding: () => import('./de/finding').then((m) => m.de),
    managers: () => import('./de/managers').then((m) => m.de),
    results: () => import('./de/results').then((m) => m.de),
    engine: () => import('./de/engine').then((m) => m.de),
    health: () => import('./de/health').then((m) => m.de),
    permissions: () => import('./de/permissions').then((m) => m.de),
    richtext: () => import('./de/richtext').then((m) => m.de),
    store: () => import('./de/store').then((m) => m.de),
    trail: () => import('./de/trail').then((m) => m.de),
    trouble: () => import('./de/trouble').then((m) => m.de),
  },
}

const catalogues: Partial<Record<Locale, Catalogue>> = {}
const loading = new Map<string, Promise<void>>()
const needed = new Set<Part>(['base'])
const translators = new Map<Locale, Translator>()
const loads = createStore(0)

export function loadLocale(locale: Locale): Promise<void> {
  const parts = [...needed]
  const name = [locale, ...parts].join('/')
  const known = loading.get(name)
  if (known) return known
  const load = Promise.all(parts.map((part) => PARTS[locale][part]())).then((tables) => {
    for (const table of tables) catalogues[locale] = { ...catalogues[locale], ...table }
    translators.clear()
    loads.set(loads.get() + 1)
  })
  loading.set(name, load)
  load.catch(() => loading.delete(name))
  return load
}

export function loadTexts(parts: readonly Part[], locale: Locale = getLocale()): Promise<void> {
  for (const part of parts) needed.add(part)
  return loadLocale(locale)
}

export function setLocale(next: Locale): void {
  storeLocale(next)
  void loadLocale(next)
}

export function useLocale(): Locale {
  const locale = useStoredLocale()
  useStore(loads)
  if (!catalogues[locale]) void loadLocale(locale)
  return locale
}

const numberFormats = new Map<Locale, Intl.NumberFormat>()
const pluralRules = new Map<Locale, Intl.PluralRules>()

function numberFormat(locale: Locale): Intl.NumberFormat {
  const cached = numberFormats.get(locale)
  if (cached) return cached
  const created = new Intl.NumberFormat(locale)
  numberFormats.set(locale, created)
  return created
}

function pluralRule(locale: Locale): Intl.PluralRules {
  const cached = pluralRules.get(locale)
  if (cached) return cached
  const created = new Intl.PluralRules(locale)
  pluralRules.set(locale, created)
  return created
}

function tableFor(locale: Locale): Catalogue | undefined {
  return catalogues[locale] ?? catalogues.en ?? catalogues.de
}

export function hasMessage(key: string, locale?: Locale): key is MessageKey {
  const table = locale ? tableFor(locale) : (catalogues.en ?? catalogues.de)
  return table !== undefined && key in table
}

export function interpolate(template: string, params: Params | undefined, locale: Locale): string {
  if (!params) return template
  return template.replace(/\{(\w+)\}/g, (_, name: string) => {
    const value = params[name]
    if (value === undefined) return `{${name}}`
    return typeof value === 'number' ? numberFormat(locale).format(value) : value
  })
}

export function translate(locale: Locale, key: MessageKey, params?: Params): string {
  const table = tableFor(locale)
  if (!table) return key
  return interpolate(table[key] ?? key, params, locale)
}

export function translatePlural(locale: Locale, base: PluralKey, count: number, params?: Params): string {
  const table = tableFor(locale)
  if (!table) return base
  const category = pluralRule(locale).select(count)
  const template = category === 'one' ? table[`${base}.one`] : table[`${base}.other`]
  return interpolate(template ?? base, { n: count, ...params }, locale)
}

export type Translator = {
  (key: MessageKey, params?: Params): string
  plural: (base: PluralKey, count: number, params?: Params) => string
}

export function translatorFor(locale: Locale): Translator {
  const cached = translators.get(locale)
  if (cached) return cached
  const created = Object.assign((key: MessageKey, params?: Params) => translate(locale, key, params), {
    plural: (base: PluralKey, count: number, params?: Params) => translatePlural(locale, base, count, params),
  })
  translators.set(locale, created)
  return created
}

export function useT(): Translator {
  const locale = useLocale()
  const current = () => translatorFor(locale)
  return useSyncExternalStore(loads.subscribe, current, current)
}

export function useFormat(): Formatter {
  return formatterFor(useLocale())
}

export function tNow(key: MessageKey, params?: Params): string {
  return translate(getLocale(), key, params)
}

export function tNowPlural(base: PluralKey, count: number, params?: Params): string {
  return translatePlural(getLocale(), base, count, params)
}

export function currentTranslator(): Translator {
  return translatorFor(getLocale())
}
