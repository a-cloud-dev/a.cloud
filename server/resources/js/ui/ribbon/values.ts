import { createContext, use, useSyncExternalStore } from 'react'
import type { RibbonValue } from '@a-cloud/ui/ribbon'

export type Fed = { values?: Record<string, RibbonValue>; shown?: readonly string[]; tab?: string }

const NONE: RibbonValue = {}
const NOTHING_SHOWN: readonly string[] = []

const sameValue = (before: RibbonValue, after: RibbonValue): boolean => JSON.stringify(before) === JSON.stringify(after)

export function createValues(first: Fed = {}) {
  let values = new Map<string, RibbonValue>()
  let shown = NOTHING_SHOWN
  let tab: string | undefined
  const listeners = new Set<() => void>()

  const take = (fed: Fed): void => {
    values = new Map(
      Object.entries(fed.values ?? {}).map(([id, value]) => {
        const before = values.get(id)
        return [id, before && sameValue(before, value) ? before : value]
      }),
    )
    const next = fed.shown ?? NOTHING_SHOWN
    if (next.join('\n') !== shown.join('\n')) shown = next
    tab = fed.tab
    listeners.forEach((listener) => listener())
  }
  take(first)

  return {
    take,
    value: (id: string) => values.get(id) ?? NONE,
    shown: () => shown,
    tab: () => tab,
    subscribe: (listener: () => void) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  }
}

export type Values = ReturnType<typeof createValues>

export type RibbonTexts = { fold: string; unfold: string; mixed: string; options: (label: string) => string; size: (columns: number, rows: number) => string; decrease: (label: string) => string; increase: (label: string) => string }

export type Ribbon = {
  values: Values
  texts: RibbonTexts
  command: (id: string, value?: string) => void
  preview: (id: string, value: string | null) => void
  picture: (file: string) => string | undefined
}

export const RibbonContext = createContext<Ribbon | null>(null)

export function useRibbon(): Ribbon {
  const ribbon = use(RibbonContext)
  if (!ribbon) throw new Error('outside a ribbon')
  return ribbon
}

export function useValue(id: string): RibbonValue {
  const { values } = useRibbon()
  const read = () => values.value(id)
  return useSyncExternalStore(values.subscribe, read, read)
}
