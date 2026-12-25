import * as Y from 'yjs'
import { later } from '../../timers'
import type { CollabRoom } from './room'
import { inPieces } from './wire'

const GATHER_MS = 40
export const RETRY_MS = 1500

export const pause = (ms: number) => new Promise<void>((resolve) => void later(resolve, ms))

export async function sendAtOnce(room: CollabRoom, version: number, update: Uint8Array, name: string): Promise<number | null> {
  let after = version
  for (const [at, piece] of inPieces(update, name).entries()) {
    const answer = await room.send(after, [piece], `${name}.${at}`)
    if (answer.outcome !== 'stored') return null
    after = answer.version
  }
  return after
}

type Batch = { name: string; op: string }

export type OutboxHost = {
  room: () => CollabRoom | null
  version: () => number
  moved: (version: number) => void
  stored: (version: number) => void
  full: () => Promise<void>
  sent: () => void
  filled: (isFilled: boolean) => void
  newName: () => string
}

export class Outbox {
  private waiting: readonly Uint8Array[] = []
  private leading: Uint8Array | null = null
  private batches: readonly Batch[] = []
  private sending: Promise<void> | null = null
  private cancel: (() => void) | null = null

  constructor(private readonly host: OutboxHost) {}

  get isEmpty(): boolean {
    return this.waiting.length === 0 && this.batches.length === 0
  }

  pending(): Uint8Array | null {
    const updates = [...(this.leading ? [this.leading] : []), ...this.waiting]
    return updates.length === 0 ? null : Y.mergeUpdates(updates)
  }

  add(update: Uint8Array): void {
    this.waiting = [...this.waiting, update]
    this.host.filled(true)
    this.flushIn(GATHER_MS)
  }

  flushIn(ms: number): void {
    if (this.cancel || this.sending) return
    this.cancel = later(() => {
      this.cancel = null
      void this.flush()
    }, ms)
  }

  clear(): void {
    this.cancel?.()
    this.cancel = null
    this.waiting = []
    this.batches = []
    this.leading = null
    this.host.filled(false)
  }

  private gather(): void {
    if (this.batches.length > 0) return
    this.leading = null
    if (this.waiting.length === 0) return this.host.filled(false)
    const name = this.host.newName()
    this.leading = Y.mergeUpdates([...this.waiting])
    this.batches = inPieces(this.leading, name).map((op, at) => ({ name: `${name}.${at}`, op }))
    this.waiting = []
  }

  flush(): Promise<void> {
    this.sending ??= this.send().finally(() => {
      this.sending = null
      if (!this.isEmpty) this.flushIn(RETRY_MS)
      else this.host.sent()
    })
    return this.sending
  }

  private async send(): Promise<void> {
    await this.drain().catch(() => undefined)
  }

  private async drain(): Promise<void> {
    for (this.gather(); this.batches.length > 0; this.gather()) {
      const room = this.host.room()
      const [first] = this.batches
      if (!room || !first) return
      const answer = await room.send(this.host.version(), [first.op], first.name)
      this.host.moved(answer.version)
      if (answer.outcome === 'full') await this.host.full()
      if (answer.outcome !== 'stored') continue
      this.host.stored(answer.version)
      this.batches = this.batches.filter((batch) => batch !== first)
    }
  }
}
