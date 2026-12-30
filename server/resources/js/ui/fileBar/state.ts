import { useSyncExternalStore } from 'react'
import type { FileBarPlainAction, FileBarPlainCommand, FileBarPlainItem, FileBarStatus, FileBarValue, FileType } from '@a-cloud/ui/filebar'
import { createStore, useStore } from '@/store'
import type { Signal } from '../theme/signal'

type Told = { title: string; status?: FileBarStatus; values?: Record<string, FileBarValue> }
type Heading = { title: string; status?: FileBarStatus }

const NONE: FileBarValue = {}

const same = (before: unknown, after: unknown): boolean => JSON.stringify(before) === JSON.stringify(after)

export function createFileState(first: Told = { title: '' }) {
  const heading = createStore<Heading>({ title: first.title, status: first.status })
  const values = createStore<ReadonlyMap<string, FileBarValue>>(new Map(Object.entries(first.values ?? {})))

  return {
    heading,
    values,
    take: ({ title, status, values: told = {} }: Told): void => {
      if (!same(heading.get(), { title, status })) heading.set({ title, status })
      const before = values.get()
      const next = Object.entries(told)
      const changed = next.length !== before.size || next.some(([id, value]) => !same(before.get(id), value))
      if (changed) values.set(new Map(next.map(([id, value]) => [id, same(before.get(id), value) ? (before.get(id) ?? value) : value])))
    },
  }
}

type FileState = ReturnType<typeof createFileState>

export type BarItem = FileBarPlainItem & { items?: BarItem[]; signal?: Signal; signalLabel?: string; href?: string }
export type BarAction = Omit<FileBarPlainAction, 'icon' | 'items'> & { items?: BarItem[]; icon?: FileBarPlainAction['icon']; href?: string; target?: string; fills?: boolean; variant?: 'filled' | 'outlined' | 'danger' | 'text' }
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

export function useHeading(state: FileState): Heading {
  return useStore(state.heading)
}

export function useFileValue(state: FileState, id: string): FileBarValue {
  const read = () => state.values.get().get(id) ?? NONE
  return useSyncExternalStore(state.values.subscribe, read, read)
}

export function useFileValues(state: FileState): ReadonlyMap<string, FileBarValue> {
  return useStore(state.values)
}
