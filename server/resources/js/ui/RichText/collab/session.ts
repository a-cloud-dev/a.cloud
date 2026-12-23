import * as Y from 'yjs'
import { later } from '../../timers'
import { Outbox } from './outbox'
import type { CollabJoin, CollabMember, CollabMessage, CollabRoom } from './room'
import { fromText, inPieces, Pieces, toText } from './wire'

const QUIET_MS = 2000
const PER_RANK_MS = 3000
const SEED_AGAIN_MS = 10_000

export const REMOTE = 'remote'

export type CollabState = { isReady: boolean; canWrite: boolean; isClosed: boolean; members: readonly CollabMember[]; self: string; generation: number }

export type CollabOptions = {
  join: CollabJoin
  seed: () => Uint8Array
  save: () => void
  newName: () => string
}

type Joined = Extract<CollabMessage, { t: 'joined' }>

const epochOf = (doc: Y.Doc): unknown => doc.getMap('meta').get('epoch')

export class CollabSession {
  doc = new Y.Doc()
  state: CollabState = { isReady: false, canWrite: false, isClosed: false, members: [], self: '', generation: 0 }
  private room: CollabRoom | null = null
  private applied = 0
  private known = 0
  private covered = 0
  private readonly pieces = new Pieces()
  private readonly outbox: Outbox
  private readonly listeners = new Set<() => void>()
  private cancelSave: (() => void) | null = null
  private cancelSeed: (() => void) | null = null

  constructor(private readonly options: CollabOptions) {
    this.outbox = new Outbox({
      room: () => (this.state.canWrite ? this.room : null),
      version: () => this.known,
      moved: (version) => (this.known = Math.max(this.known, version)),
      full: () => this.save(),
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
    this.cancelSave?.()
    this.cancelSeed?.()
    this.outbox.stop()
    const room = this.room
    void this.outbox
      .flush()
      .then(() => this.saveNow())
      .finally(() => room?.leave())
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
    if (message.snapshot && this.isAnotherText(message)) this.restart()
    this.known = message.version
    this.set({ self: message.member, canWrite: message.write })
    if (message.snapshot) this.covered = this.applied = message.snapshot.version
    if (message.snapshot?.data) Y.applyUpdate(this.doc, fromText(message.snapshot.data), REMOTE)
    this.take(message.ops.map((op) => op.data), message.ops.at(-1)?.seq)
    if (this.state.isReady) this.outbox.flushIn(0)
    else this.seed()
  }

  private isAnotherText({ snapshot, ops }: Joined): boolean {
    if (!this.state.isReady) return false
    const incoming = new Y.Doc()
    const pieces = new Pieces()
    if (snapshot?.data) Y.applyUpdate(incoming, fromText(snapshot.data))
    ops.map((op) => pieces.take(op.data)).forEach((update) => update && Y.applyUpdate(incoming, update))
    return epochOf(incoming) !== epochOf(this.doc)
  }

  private take(ops: readonly string[], last: number | undefined): void {
    ops.map((op) => this.pieces.take(op)).forEach((update) => update && Y.applyUpdate(this.doc, update, REMOTE))
    this.applied = Math.max(this.applied, last ?? 0)
    this.known = Math.max(this.known, this.applied)
    if (!this.state.isReady && epochOf(this.doc) !== undefined) this.ready()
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
    const first = new Y.Doc()
    first.getMap('meta').set('epoch', this.options.newName())
    Y.applyUpdate(first, this.options.seed())
    const update = Y.encodeStateAsUpdate(first)
    const stored = await this.sendFirst(update)
    if (stored === null || this.state.isReady) return
    Y.applyUpdate(this.doc, update, REMOTE)
    this.applied = this.known = this.covered = stored
    this.ready()
  }

  private async sendFirst(update: Uint8Array): Promise<number | null> {
    const name = this.options.newName()
    let after = this.known
    for (const [at, piece] of inPieces(update, name).entries()) {
      const answer = await this.room?.send(after, [piece], `${name}.${at}`)
      if (answer?.outcome !== 'stored') return null
      after = answer.version
    }
    return after
  }

  private allow(write: boolean): void {
    this.set({ canWrite: write })
    if (!write) return
    if (this.state.isReady) this.outbox.flushIn(0)
    else this.seed()
  }

  private closed(reason: 'revoked' | 'updated' | 'reverted'): void {
    this.room = null
    if (reason !== 'reverted') {
      this.set({ canWrite: false, isClosed: true })
      return
    }
    this.restart()
    this.start()
  }

  private restart(): void {
    this.outbox.clear()
    this.pieces.forget()
    this.cancelSave?.()
    this.doc.destroy()
    this.doc = new Y.Doc()
    this.applied = 0
    this.known = 0
    this.covered = 0
    this.watch()
    this.set({ isReady: false, generation: this.state.generation + 1 })
  }

  private rank(): number {
    const writers = this.state.members.filter((member) => member.state?.includes('"w":true')).map((member) => member.member)
    return Math.max(0, [...writers].sort().indexOf(this.state.self))
  }

  private planSave(): void {
    this.cancelSave?.()
    if (!this.state.canWrite || this.applied <= this.covered) return
    this.cancelSave = later(() => void this.saveNow(), QUIET_MS + this.rank() * PER_RANK_MS)
  }

  private async saveNow(): Promise<void> {
    if (!this.state.isReady || !this.state.canWrite || this.applied <= this.covered) return
    if (!this.outbox.isEmpty || this.applied < this.known) return
    await this.save().catch(() => undefined)
  }

  private async save(): Promise<void> {
    if (this.pieces.incomplete || !this.room) return
    const version = this.applied
    this.covered = version
    await this.room.snapshot(version, toText(Y.encodeStateAsUpdate(this.doc)))
    this.options.save()
  }
}
