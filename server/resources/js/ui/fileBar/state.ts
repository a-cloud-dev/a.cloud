import { useSyncExternalStore } from 'react'
import type { FileBarPlainAction, FileBarPlainCommand, FileBarStatus, FileBarValue, FileType } from '@a-cloud/ui/filebar'

export type Told = { title: string; status?: FileBarStatus; values?: Record<string, FileBarValue> }
export type Heading = { title: string; status?: FileBarStatus }

const NONE: FileBarValue = {}

const same = (before: unknown, after: unknown): boolean => JSON.stringify(before) === JSON.stringify(after)

export function createFileState(first: Told = { title: '' }) {
  let heading: Heading = { title: first.title, status: first.status }
  let values = new Map(Object.entries(first.values ?? {}))
  const listeners = new Set<() => void>()

  return {
    take: ({ title, status, values: told = {} }: Told): void => {
      if (!same(heading, { title, status })) heading = { title, status }
      const next = Object.entries(told)
      const changed = next.length !== values.size || next.some(([id, value]) => !same(values.get(id), value))
      if (changed) values = new Map(next.map(([id, value]) => [id, same(values.get(id), value) ? (values.get(id) ?? value) : value]))
      listeners.forEach((listener) => listener())
    },
    heading: () => heading,
    values: (): ReadonlyMap<string, FileBarValue> => values,
    subscribe: (listener: () => void) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  }
}

export type FileState = ReturnType<typeof createFileState>

export type BarAction = Omit<FileBarPlainAction, 'icon'> & { icon?: FileBarPlainAction['icon']; href?: string; target?: string; fills?: boolean; variant?: 'filled' | 'outlined' | 'danger' | 'text' }
export type BarTarget = { state: FileState; press: (id: string) => void }

export type OpenFile = BarTarget & {
  icon: FileType | { src: string }
  back?: { label: string; href?: string; go: () => void }
  start: readonly FileBarPlainAction[]
  end: readonly FileBarPlainAction[]
  search?: { placeholder: string; commands: readonly FileBarPlainCommand[]; find?: (text: string) => void }
  focus: () => void
  pressTitle?: () => void
  rename?: (name: string) => void
}

export type OpenPage = BarTarget & {
  title?: string
  colour?: string
  back?: { label: string; go: () => void }
  start?: readonly BarAction[]
  end: readonly BarAction[]
}

export type FileTexts = { more: string; rename: string; save: string; cancel: string }

export function useHeading(state: FileState): Heading {
  return useSyncExternalStore(state.subscribe, state.heading, state.heading)
}

export function useFileValue(state: FileState, id: string): FileBarValue {
  const read = () => state.values().get(id) ?? NONE
  return useSyncExternalStore(state.subscribe, read, read)
}

export function useFileValues(state: FileState): ReadonlyMap<string, FileBarValue> {
  return useSyncExternalStore(state.subscribe, state.values, state.values)
}
