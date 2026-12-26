import * as Y from 'yjs'
import { later } from '../../timers'
import { epochIn, epochOf, startOf } from './epoch'
import type { Words } from './keptWords'
import { holdPlace, markUnsent, releasePlace, wordsLeftAt, type Leaver } from './leaving'
import { Outbox, pause, RETRY_MS, sendAtOnce } from './outbox'
import type { CollabMessage, CollabRoom } from './room'
import { rankOf, writesAlone } from './roster'
import { AT_THE_DOOR, type CollabOptions, type CollabState } from './state'
import { fromText, inPieces, Pieces, toText } from './wire'

const QUIET_MS = 2000
const PER_RANK_MS = 3000
const SEED_AGAIN_MS = 10_000
const LEAVE_MS = 5 * 60_000
const FLUSH_MS = 10_000
const STEP_MS = 50
const RENEWED_MS = 3000

export const REMOTE = 'remote'

type Joined = Extract<CollabMessage, { t: 'joined' }>

export class CollabSession implements Leaver {
  doc = new Y.Doc()
  state = AT_THE_DOOR
  private room: CollabRoom | null = null
  private applied = 0
  private known = 0
  private covered = 0
  private told = 0
  private isLeaving = false
  private isHandedOver = false
  private isOutdated = false
  private readonly pieces = new Pieces()
  private readonly outbox: Outbox
  private readonly listeners = new Set<() => void>()
  private cancelSave: (() => void) | null = null
  private cancelSeed: (() => void) | null = null
  private cancelTold: (() => void) | null = null

  constructor(private readonly options: CollabOptions) {
    this.outbox = new Outbox({
      room: () => (this.state.canWrite ? this.room : null),
      version: () => this.known,
      moved: (version) => (this.known = Math.max(this.known, version)),
      stored: (version) => {
        if (this.applied === version - 1) this.applied = version
      },
      filled: (isFilled) => markUnsent(this, isFilled),
      full: async () => {
        if (await this.store()) this.tell()
      },
      sent: () => this.planSave(),
      newName: options.newName,
    })
    this.watch()
  }

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  current = (): CollabState => this.state

  start(): void {
    this.room = this.options.join((message) => this.receive(message))
  }

  announce(state: string): void {
    void this.room?.presence(state).catch(() => undefined)
  }

  stop(): void {
    this.isLeaving = true
    this.cancelSave?.()
    this.cancelSeed?.()
    this.cancelTold?.()
    holdPlace(this.options.place, this)
    void this.leave()
  }

  async flush(): Promise<boolean> {
    const until = Date.now() + FLUSH_MS
    if (!this.state.canWrite) return this.outbox.isEmpty
    while (!this.isSettled()) {
      if (!this.room || Date.now() >= until) return false
      await Promise.race([this.outbox.flush(), pause(STEP_MS)])
      if (!this.isSettled()) await pause(STEP_MS)
    }
    try {
      await this.store()
    } catch {
      return false
    }
    this.tell()
    return true
  }

  vouch(): void {
    this.doc.getMap('meta').set('read', this.options.newName())
    void this.flush()
  }

  hurry(): void {
    const update = this.outbox.pending()
    if (!update || !this.room || !this.state.canWrite) return
    const name = this.options.newName()
    const ops = inPieces(update, name)
    for (const after of [this.known, this.known + 1]) this.room.hurry(after, ops, name)
  }

  unsent(): Words | null {
    const update = this.outbox.pending()
    return update && { place: this.options.place, epoch: epochOf(this.doc), update }
  }

  handOver(epoch: unknown): Uint8Array | null {
    if (epochOf(this.doc) !== epoch) return null
    const update = this.outbox.pending()
    this.isHandedOver = true
    this.outbox.clear()
    return update
  }

  private async leave(): Promise<void> {
    const start = Date.now()
    while (this.hasWordsToGive() && Date.now() - start < (this.outbox.isEmpty ? FLUSH_MS : LEAVE_MS)) {
      await this.outbox.flush()
      if (!this.isSettled()) await pause(this.outbox.isEmpty ? STEP_MS : RETRY_MS)
    }
    if (writesAlone(this.state.members, this.state.self) && !this.isHandedOver && this.state.canWrite && this.isSettled()) await this.store().catch(() => undefined)
    if (this.applied > this.told && this.state.isReady) this.tell()
    this.outbox.clear()
    releasePlace(this.options.place, this)
    this.room?.leave()
  }

  private hasWordsToGive(): boolean {
    if (this.isOutdated) return this.state.isReady && !this.outbox.isEmpty
    return this.state.isReady && !this.isSettled() && this.room !== null && this.state.canWrite
  }

  private isSettled(): boolean {
    return this.state.isReady && this.outbox.isEmpty && this.applied >= this.known && !this.pieces.incomplete
  }

  private compare(): void {
    if (!this.state.isReady || !this.state.canWrite) return
    wordsLeftAt(this.options.place, epochOf(this.doc)).forEach((left) => Y.applyUpdate(this.doc, left))
    this.options.caughtUp()
  }

  private set(change: Partial<CollabState>): void {
    this.state = { ...this.state, ...change }
    this.listeners.forEach((listener) => listener())
  }

  private watch(): void {
    this.doc.on('update', (update: Uint8Array, origin: unknown) => {
      if (origin === REMOTE) return
      this.outbox.add(update)
    })
  }

  private receive(message: CollabMessage): void {
    if (message.t === 'joined') this.joined(message)
    if (message.t === 'ops') this.take(message.ops.map((op) => op.data), message.ops.at(-1)?.seq)
    if (message.t === 'presence') this.set({ members: message.members })
    if (message.t === 'rights') this.allow(message.write)
    if (message.t === 'closed') this.closed(message.reason)
  }

  private joined(message: Joined): void {
    if (message.snapshot && this.state.isReady && epochIn(message) !== epochOf(this.doc)) this.restart()
    this.known = message.version
    this.set({ self: message.member, canWrite: message.write })
    if (message.snapshot) this.covered = this.applied = message.snapshot.version
    if (message.snapshot?.data) Y.applyUpdate(this.doc, fromText(message.snapshot.data), REMOTE)
    const wasReady = this.state.isReady
    this.take(message.ops.map((op) => op.data), message.ops.at(-1)?.seq)
    if (wasReady) this.compare()
    if (this.state.isReady) this.outbox.flushIn(0)
    else this.seed()
  }

  private take(ops: readonly string[], last: number | undefined): void {
    ops.map((op) => this.pieces.take(op)).forEach((update) => update && Y.applyUpdate(this.doc, update, REMOTE))
    this.applied = Math.max(this.applied, last ?? 0)
    this.known = Math.max(this.known, this.applied)
    if (!this.state.isReady && epochOf(this.doc) !== undefined) {
      this.ready()
      this.compare()
    }
    if (ops.length > 0) this.planSave()
  }

  private ready(): void {
    this.cancelSeed?.()
    this.set({ isReady: true })
  }

  private seed(): void {
    if (this.state.isReady || !this.state.canWrite) return
    this.cancelSeed?.()
    if (this.pieces.incomplete) {
      this.cancelSeed = later(() => {
        this.pieces.forget()
        this.seed()
      }, SEED_AGAIN_MS)
      return
    }
    void this.sendSeed().catch(() => {
      this.cancelSeed = later(() => this.seed(), QUIET_MS)
    })
  }

  private async sendSeed(): Promise<void> {
    const update = startOf(this.options.seed(), this.options.newName())
    const stored = this.room && (await sendAtOnce(this.room, this.known, update, this.options.newName()))
    if (stored === null || this.state.isReady) return
    Y.applyUpdate(this.doc, update, REMOTE)
    this.applied = this.known = this.covered = this.told = stored
    this.ready()
  }

  private allow(write: boolean): void {
    const isNew = write && !this.state.canWrite
    this.set({ canWrite: write })
    if (!write) return
    if (isNew) this.compare()
    if (this.state.isReady) this.outbox.flushIn(0)
    else this.seed()
  }

  private closed(reason: 'revoked' | 'updated' | 'reverted' | 'full'): void {
    if (reason === 'updated') this.options.outdated?.()
    this.room = null
    if (reason === 'updated') {
      this.isOutdated = true
      this.set({ canWrite: false })
      this.cancelTold = later(() => this.set({ closed: reason }), RENEWED_MS)
      return
    }
    if (reason !== 'reverted') return this.set({ canWrite: false, closed: reason })
    this.restart()
    if (!this.isLeaving) this.start()
  }

  private restart(): void {
    this.outbox.clear()
    this.pieces.forget()
    this.cancelSave?.()
    this.doc.destroy()
    this.doc = new Y.Doc()
    this.applied = this.known = this.covered = this.told = 0
    this.watch()
    this.set({ isReady: false, generation: this.state.generation + 1 })
  }

  private rank(): number {
    return rankOf(this.state.members, this.state.self)
  }

  private planSave(): void {
    this.cancelSave?.()
    if (this.isLeaving || !this.state.canWrite || this.applied <= this.covered) return
    this.cancelSave = later(() => void this.saveNow(), QUIET_MS + this.rank() * PER_RANK_MS)
  }

  private async saveNow(): Promise<void> {
    if (!this.state.canWrite || this.applied <= this.covered || !this.isSettled()) return
    try {
      const isMine = await this.store()
      if (isMine || this.rank() === 0) this.tell()
    } catch {
      this.planSave()
    }
  }

  private tell(): void {
    this.told = this.applied
    this.options.save()
  }

  private async store(): Promise<boolean> {
    if (this.pieces.incomplete || !this.room || this.applied <= this.covered) return false
    const [version, before] = [this.applied, this.covered]
    this.covered = version
    try {
      return await this.room.snapshot(version, toText(Y.encodeStateAsUpdate(this.doc)))
    } catch (failure) {
      this.covered = before
      throw failure
    }
  }
}
