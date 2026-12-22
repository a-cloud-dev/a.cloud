import { useSyncExternalStore } from 'react'
import type { MailRef } from '@/types/api'
import type { ComposeInit } from '../model/compose'
import { merge, start, type Form } from '../model/form'

export type Drafts = { last: MailRef | null; queue: Promise<unknown> }

export type Compose = { init: ComposeInit; form: Form; drafts: Drafts; large: boolean; minimized: boolean }

type State = Compose | null

let current: State = null
const listeners = new Set<() => void>()

function publish(next: State): void {
  current = next
  listeners.forEach((listener) => listener())
}

export function openCompose(init: ComposeInit): void {
  publish({ init, form: start(init), drafts: { last: init.draft, queue: Promise.resolve() }, large: false, minimized: false })
}

export function editCompose(id: number, change: Partial<Form>): void {
  if (current?.init.id === id) publish({ ...current, form: merge(current.form, change) })
}

export function saveInTurn(drafts: Drafts, save: (last: MailRef | null) => Promise<MailRef | null>): Promise<boolean> {
  const turn = drafts.queue.then(async () => {
    try {
      drafts.last = await save(drafts.last)
      return true
    } catch {
      return false
    }
  })
  drafts.queue = turn
  return turn
}

export function closeCompose(): void {
  publish(null)
}

export function toggleLarge(): void {
  if (current) publish({ ...current, large: !current.large, minimized: false })
}

export function toggleMinimized(): void {
  if (current) publish({ ...current, minimized: !current.minimized, large: false })
}

export function useCompose(): State {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    () => current,
    () => null,
  )
}
