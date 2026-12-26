import type { FileEntry } from '@/types/api'
import { emptyQueue, nextQueued, reduce, uploadingCount, type ConflictChoice, type QueueEvent, type QueueState, type UploadError, type UploadItem } from './queueState'

export type PendingFile = { file: File; dirs: readonly string[] }

export type SendOptions = {
  signal: AbortSignal
  onProgress: (loaded: number) => void
  onConflict: ConflictChoice | undefined
}

export type UploadDeps = {
  send: (file: File, parentId: number, options: SendOptions) => Promise<FileEntry>
  ensureFolder: (parentId: number, name: string) => Promise<number>
  isConflict: (failure: unknown) => boolean
  messageOf: (failure: unknown) => UploadError
  isAbort: (failure: unknown) => boolean
}

export const MAX_PARALLEL = 4

export class UploadRunner {
  private state: QueueState = emptyQueue
  private readonly files = new Map<number, File>()
  private readonly controllers = new Map<number, AbortController>()
  private readonly folders = new Map<string, Promise<number>>()
  private readonly listeners = new Set<() => void>()
  private readonly finished = new Set<(parentId: number) => void>()

  constructor(
    private readonly deps: UploadDeps,
    private readonly parallel: number = MAX_PARALLEL,
  ) {}

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  getSnapshot = (): readonly UploadItem[] => this.state.items

  onFinished(listener: (parentId: number) => void): () => void {
    this.finished.add(listener)
    return () => this.finished.delete(listener)
  }

  add(pending: readonly PendingFile[], parentId: number): void {
    const firstId = this.state.nextId
    pending.forEach(({ file }, index) => this.files.set(firstId + index, file))
    this.dispatch({
      type: 'add',
      parentId,
      files: pending.map(({ file, dirs }) => ({ name: file.name, size: file.size, mime: file.type, dirs })),
    })
  }

  cancel(id: number): void {
    this.controllers.get(id)?.abort()
    this.dispatch({ type: 'cancel', id })
  }

  cancelAll(): void {
    for (const item of this.state.items) this.cancel(item.id)
  }

  retry(id: number): void {
    this.dispatch({ type: 'retry', id })
  }

  resolveConflict(id: number, choice: ConflictChoice): void {
    this.dispatch({ type: 'resolve', id, choice })
  }

  clearFinished(): void {
    this.dispatch({ type: 'clearFinished' })
  }

  private dispatch(event: QueueEvent): void {
    this.state = reduce(this.state, event)
    this.listeners.forEach((listener) => listener())
    this.pump()
  }

  private pump(): void {
    while (uploadingCount(this.state) < this.parallel) {
      const next = nextQueued(this.state)
      if (!next) return
      this.state = reduce(this.state, { type: 'start', id: next.id })
      this.listeners.forEach((listener) => listener())
      void this.run(next)
    }
  }

  private resolveParent(parentId: number, dirs: readonly string[]): Promise<number> {
    return dirs.reduce<Promise<number>>((chain, name, index) => {
      const key = `${parentId}/${dirs.slice(0, index + 1).join('/')}`
      return chain.then((current) => {
        const cached = this.folders.get(key)
        if (cached) return cached
        const created = this.deps.ensureFolder(current, name)
        this.folders.set(key, created)
        created.catch(() => this.folders.delete(key))
        return created
      })
    }, Promise.resolve(parentId))
  }

  private async run(item: UploadItem): Promise<void> {
    const file = this.files.get(item.id)
    if (!file) return
    const controller = new AbortController()
    this.controllers.set(item.id, controller)
    try {
      const parent = await this.resolveParent(item.parentId, item.dirs)
      if (controller.signal.aborted) throw new DOMException('aborted', 'AbortError')
      const entry = await this.deps.send(file, parent, {
        signal: controller.signal,
        onConflict: item.choice ?? undefined,
        onProgress: (loaded) => this.dispatch({ type: 'progress', id: item.id, loaded }),
      })
      this.controllers.delete(item.id)
      this.dispatch({ type: 'done', id: item.id, entry })
      this.finished.forEach((listener) => listener(parent))
    } catch (failure) {
      this.controllers.delete(item.id)
      if (this.deps.isAbort(failure)) this.dispatch({ type: 'aborted', id: item.id })
      else if (this.deps.isConflict(failure)) this.dispatch({ type: 'conflict', id: item.id })
      else this.dispatch({ type: 'failed', id: item.id, message: this.deps.messageOf(failure) })
    }
  }
}
