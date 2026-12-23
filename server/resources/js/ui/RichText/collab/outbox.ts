import * as Y from 'yjs'
import { later } from '../../timers'
import type { CollabRoom } from './room'
import { inPieces } from './wire'

const GATHER_MS = 40
const RETRY_MS = 1500

type Batch = { name: string; op: string }

export type OutboxHost = {
  room: () => CollabRoom | null
  version: () => number
  moved: (version: number) => void
  full: () => Promise<void>
  sent: () => void
  newName: () => string
}

export class Outbox {
  private waiting: Uint8Array[] = []
  private batches: readonly Batch[] = []
  private isSending = false
  private cancel: (() => void) | null = null

  constructor(private readonly host: OutboxHost) {}

  get isEmpty(): boolean {
    return this.waiting.length === 0 && this.batches.length === 0
  }

  add(update: Uint8Array): void {
    this.waiting = [...this.waiting, update]
    this.flushIn(GATHER_MS)
  }

  flushIn(ms: number): void {
    if (this.cancel || this.isSending) return
    this.cancel = later(() => {
      this.cancel = null
      void this.flush()
    }, ms)
  }

  stop(): void {
    this.cancel?.()
    this.cancel = null
  }

  clear(): void {
    this.stop()
    this.waiting = []
    this.batches = []
  }

  private gather(): void {
    if (this.batches.length > 0 || this.waiting.length === 0) return
    const name = this.host.newName()
    const pieces = inPieces(Y.mergeUpdates(this.waiting), name)
    this.batches = pieces.map((op, at) => ({ name: `${name}.${at}`, op }))
    this.waiting = []
  }

  async flush(): Promise<void> {
    if (this.isSending) return
    this.isSending = true
    try {
      await this.drain()
      this.isSending = false
      this.host.sent()
    } catch {
      this.isSending = false
      this.flushIn(RETRY_MS)
    }
  }

  private async drain(): Promise<void> {
    for (this.gather(); this.batches.length > 0; this.gather()) {
      const room = this.host.room()
      const [first] = this.batches
      if (!room || !first) return
      const answer = await room.send(this.host.version(), [first.op], first.name)
      this.host.moved(answer.version)
      if (answer.outcome === 'full') await this.host.full()
      if (answer.outcome === 'stored') this.batches = this.batches.slice(1)
    }
  }
}
