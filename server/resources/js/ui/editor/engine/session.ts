import { later } from '@/ui/timers'
import { buildMenu, shortcutIndex, type MenuTab } from './commands'
import { openBackend, type EngineAssetOverride } from './loader'
import { EngineFailure } from './worker'
import type { CommandDescriptor, CommittedOp, PendingOp, EngineBackend, EngineKind, EngineState, HistoryMode, Outcome, Raster, TileQuery, ViewInfo } from './types'

type Listener = () => void

function parse<T>(text: string): T {
  const value: T = JSON.parse(text)
  return value
}

export type Origin = 'local' | 'remote'

export type CollabRoute = { handles: (command: CommandDescriptor) => boolean; run: (command: CommandDescriptor, params: unknown) => Promise<boolean> }

export type RunHook = (command: string, params: unknown, outcome: Outcome) => void

const COMMANDS_DELAY_MS = 300

export class EngineSession {
  private listeners = new Set<Listener>()
  private commandList: CommandDescriptor[] = []
  private shortcuts = new Map<string, string>()
  private viewCache: ViewInfo
  private stateCache: EngineState
  private tiles = new Map<string, Promise<Raster>>()
  private lastOutcome: Outcome | null = null
  private dirty: number | null = null
  private chain: Promise<unknown> = Promise.resolve()
  private lane: Promise<unknown> = Promise.resolve()
  private windows = new Map<string, unknown>()
  private refreshCommands: (() => void) | null = null
  private stop: (() => void) | null = null
  onRun: RunHook | null = null
  route: CollabRoute | null = null
  prepare: ((command: string, params: unknown) => unknown) | null = null
  version = 0
  trapped = false

  private constructor(private backend: EngineBackend, readonly kind: EngineKind, state: EngineState, view: ViewInfo, commands: CommandDescriptor[]) {
    this.stateCache = state
    this.viewCache = view
    this.setCommands(commands)
  }

  static async fromBackend(backend: EngineBackend, kind: EngineKind): Promise<EngineSession> {
    const [state, view, commands] = await Promise.all([backend.state(), backend.view('{}'), backend.commands()])
    return new EngineSession(backend, kind, parse<EngineState>(state), parse<ViewInfo>(view), parse<CommandDescriptor[]>(commands))
  }

  static async open(
    kind: EngineKind,
    name: string,
    bytes: Uint8Array,
    fonts: readonly Uint8Array[] = [],
    override?: EngineAssetOverride,
  ): Promise<EngineSession> {
    const opened = await openBackend(kind, name, bytes, fonts, override)
    const session = await EngineSession.fromBackend(opened.backend, kind)
    session.stop = opened.stop
    return session
  }

  dispose(): void {
    this.stop?.()
  }

  subscribe = (listener: Listener): (() => void) => {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  getVersion = (): number => this.version

  settled = async (): Promise<void> => {
    await this.lane
    await this.chain
  }

  commands = (): readonly CommandDescriptor[] => this.commandList

  menu(tabs: readonly string[]): MenuTab[] {
    return buildMenu(this.commandList, tabs)
  }

  commandForShortcut(shortcut: string): string | undefined {
    return this.shortcuts.get(shortcut)
  }

  state = (): EngineState => this.stateCache

  outcome(): Outcome | null {
    return this.lastOutcome
  }

  view = (): ViewInfo => this.viewCache

  historyDepth = (): number => this.stateCache.undoDepth

  takeDirty(): number | null {
    const taken = this.dirty
    this.dirty = null
    return taken
  }

  tile(query: TileQuery): Promise<Raster> {
    const key = `${this.stateCache.revision}:${query.page}:${query.x}:${query.y}:${query.w}:${query.h}:${query.scale}`
    const known = this.tiles.get(key)
    if (known) return known
    const made = this.enqueue(async () => {
      const raw = await this.backend.tile(JSON.stringify(query))
      return { width: raw.width, height: raw.height, rgba: new Uint8ClampedArray(raw.rgba) }
    })
    if (this.tiles.size > 64) {
      const oldest = this.tiles.keys().next()
      if (!oldest.done) this.tiles.delete(oldest.value)
    }
    this.tiles.set(key, made)
    return made
  }

  window(query: unknown): Promise<unknown> {
    const key = JSON.stringify(query)
    return this.enqueue(async () => {
      const found: unknown = JSON.parse(await this.backend.view(key))
      this.windows.set(key, found)
      return found
    })
  }

  forgetWindow(query: unknown): void {
    this.windows.delete(JSON.stringify(query))
  }

  lastWindow(query: unknown): unknown {
    return this.windows.get(JSON.stringify(query)) ?? null
  }

  query(id: string, params: unknown = {}): Promise<unknown> {
    return this.enqueue(async () => {
      try {
        return parse<Outcome>(await this.backend.run(id, JSON.stringify(params))).result
      } catch {
        return null
      }
    })
  }

  run = (command: string, params: unknown = {}, origin: Origin = 'local'): Promise<boolean> => {
    if (origin !== 'local') return this.direct(command, params, origin)
    const turn = this.lane.then(() => {
      const prepared = this.prepare ? this.prepare(command, params) : params
      const descriptor = this.commandList.find((candidate) => candidate.id === command)
      return this.route && descriptor && this.route.handles(descriptor) ? this.route.run(descriptor, prepared) : this.direct(command, prepared, origin)
    })
    this.lane = turn.catch(() => false)
    return turn
  }

  direct = (command: string, params: unknown, origin: Origin): Promise<boolean> =>
    this.step(() => this.backend.run(command, JSON.stringify(params)), (outcome) => {
      if (origin === 'local') this.onRun?.(command, params, outcome)
    }, this.kind === 'pdf' && command === 'page.select')

  runRemote = (command: string, params: unknown = {}): Promise<boolean> => this.step(() => this.backend.runRemote(command, JSON.stringify(params)))

  applyCommitted(op: CommittedOp): Promise<boolean> {
    return this.step(() => this.backend.applyCommitted(JSON.stringify(op)))
  }

  applyPending(op: PendingOp): Promise<boolean> {
    return this.step(() => this.backend.applyPending(JSON.stringify(op)))
  }

  restoreSelection(selection: unknown): Promise<boolean> {
    return this.direct('select.range', selection, 'remote')
  }

  rewindPending(): Promise<boolean> {
    return this.step(() => this.backend.rewindPending())
  }

  anchoredParams(params: unknown): Promise<unknown> {
    return this.enqueue(async () => JSON.parse(await this.backend.anchoredParams(JSON.stringify(params))))
  }

  undo = (): Promise<boolean> => this.step(() => this.backend.undo(), (outcome) => this.onRun?.('edit.undo', {}, outcome))

  redo = (): Promise<boolean> => this.step(() => this.backend.redo(), (outcome) => this.onRun?.('edit.redo', {}, outcome))

  setHistoryMode(mode: HistoryMode): Promise<void> {
    return this.enqueue(async () => void (await this.backend.setHistoryMode(mode)))
  }

  setAuthorName(name: string): Promise<void> {
    return this.enqueue(async () => void (await this.backend.setAuthorName(name)))
  }

  setAuthor(author: string): Promise<void> {
    return this.enqueue(async () => void (await this.backend.setAuthor(author)))
  }

  setAutocorrect(on: boolean): Promise<void> {
    return this.enqueue(async () => void (await this.backend.setAutocorrect(on)))
  }

  save(format: string): Promise<Uint8Array<ArrayBuffer>> {
    return this.enqueue(async () => Uint8Array.from(await this.backend.save(format)))
  }

  async recover(): Promise<void> {
    await this.enqueue(async () => {
      if (!this.backend.recover) throw new Error('This session cannot be reopened')
      await this.backend.recover()
      this.trapped = false
      this.tiles.clear()
      await this.pull(true)
    })
    this.version += 1
    this.emit()
  }

  routeThrough(route: CollabRoute | null): void {
    this.route = route
  }

  private enqueue<T>(work: () => Promise<T>): Promise<T> {
    const result = this.chain.then(work, work)
    this.chain = result.catch(() => undefined)
    return result
  }

  private step(call: () => string | Promise<string>, after?: (outcome: Outcome) => void, refreshView = false): Promise<boolean> {
    return this.enqueue(async () => {
      try {
        const outcome = parse<Outcome>(await call())
        await this.apply(outcome, refreshView)
        after?.(outcome)
        return true
      } catch (cause) {
        if (cause instanceof EngineFailure && cause.trapped) {
          this.trapped = true
          this.emit()
        }
        return false
      }
    })
  }

  private async apply(outcome: Outcome, refreshView: boolean): Promise<void> {
    this.lastOutcome = outcome
    if (outcome.changed) {
      this.tiles.clear()
      this.dirty = Math.min(this.dirty ?? Number.MAX_SAFE_INTEGER, outcome.dirtyFromPage ?? 0)
    }
    await this.pull(refreshView || outcome.changed || outcome.selectionChanged)
    this.version += 1
    this.emit()
  }

  private async pull(all: boolean): Promise<void> {
    const [state, view] = await Promise.all([this.backend.state(), all ? this.backend.view('{}') : null])
    this.stateCache = parse<EngineState>(state)
    if (view !== null) this.viewCache = parse<ViewInfo>(view)
    if (all) {
      this.scheduleCommands()
      await this.refreshWindows()
    }
  }

  private async refreshWindows(): Promise<void> {
    for (const key of [...this.windows.keys()]) this.windows.set(key, JSON.parse(await this.backend.view(key)))
  }

  private scheduleCommands(): void {
    this.refreshCommands?.()
    this.refreshCommands = later(() => {
      this.refreshCommands = null
      void this.enqueue(async () => {
        this.setCommands(parse<CommandDescriptor[]>(await this.backend.commands()))
        this.version += 1
        this.emit()
      })
    }, COMMANDS_DELAY_MS)
  }

  private setCommands(commands: CommandDescriptor[]): void {
    this.commandList = commands
    this.shortcuts = shortcutIndex(commands)
  }

  private emit(): void {
    for (const listener of this.listeners) listener()
  }
}
