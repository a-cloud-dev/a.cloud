import type { Errors, Json } from '@a-cloud/ui/protocol'
import { createStore } from '@/ui/store'
import { later } from '@/ui/timers'

const SETTLE_MS = 30

export type Link = {
  emit: (node: number, name: string, detail: Json) => number
  answered: () => number
  running: () => number
  subscribe: (listener: () => void) => () => unknown
}

export type Sent = {
  name?: string
  scope: string
  node: number
  detail: Json
  order: () => string
  refused: (errors: Errors) => void
}

type Open = { sent: Sent; before: string; seq: number }

const NONE: readonly Json[] = []

export function createMoves(link: Link) {
  let open: readonly Open[] = []
  const shown = createStore<ReadonlyMap<string, readonly Json[]>>(new Map())
  let errors: Errors = {}
  let watching: (() => unknown) | null = null
  let cancel: (() => void) | null = null
  let settling: number | null = null

  const change = (next: readonly Open[]) => {
    open = next
    const scopes = new Map<string, readonly Json[]>()
    for (const { sent } of open) scopes.set(sent.scope, [...(scopes.get(sent.scope) ?? []), sent.detail])
    shown.set(scopes)
  }

  const rest = () => {
    watching?.()
    watching = null
    cancel?.()
    cancel = null
    settling = null
    errors = {}
  }

  const finish = () => {
    const done = open
    const failures = errors
    rest()
    change([])
    const first = new Map<string, Open>()
    for (const entry of done) if (!first.has(entry.sent.scope)) first.set(entry.sent.scope, entry)
    const failed = Object.keys(failures).length > 0
    for (const { sent, before } of first.values()) if (failed || sent.order() === before) sent.refused(failures)
  }

  const waited = () => {
    const last = open.at(-1)
    if (!last || link.running() > 0 || link.answered() < last.seq) return
    if (settling !== null) {
      if (link.answered() >= settling) finish()
      return
    }
    if (cancel !== null) return
    cancel = later(() => {
      cancel = null
      if (link.running() === 0) settling = link.emit(0, 'settled', null)
      waited()
    }, SETTLE_MS)
  }

  return {
    subscribe: shown.subscribe,
    pending: (scope: string): readonly Json[] => shown.get().get(scope) ?? NONE,
    send: (sent: Sent) => {
      const before = sent.order()
      const seq = link.emit(sent.node, sent.name ?? 'move', sent.detail)
      settling = null
      change([...open, { sent, before, seq }])
      watching ??= link.subscribe(waited)
    },
    failed: (failures: Errors) => {
      if (open.length > 0) errors = { ...errors, ...failures }
    },
    drop: () => {
      rest()
      change([])
    },
  }
}

export type Moves = ReturnType<typeof createMoves>
