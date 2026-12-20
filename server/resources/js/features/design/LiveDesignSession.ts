import { openDesignFileSocket } from '@/http/designFileSocket'
import { later } from '@/ui/timers'
import type { DesignEngine, DesignLiveUpdate, DesignPeer } from './engineClient'
import type { DesignAction, DesignRender, DesignSnapshot } from './model'

const CONNECT_DEADLINE = 15_000
const MAX_INCOMING = 16 * 1024 * 1024
const MAX_QUEUED = 24 * 1024 * 1024
const MAX_BUFFERED = 4 * 1024 * 1024
const OPEN = 1

export type LiveWorkspace = {
  snapshot: DesignSnapshot
  render: DesignRender
  pending: boolean
  readOnly: boolean
  peers: readonly DesignPeer[]
  state: 'live' | 'fenced'
}

type LiveEngine = Pick<DesignEngine, 'liveHello' | 'liveApply' | 'liveRun' | 'liveFence' | 'livePresence' | 'render' | 'run'>

type Socket = Pick<WebSocket, 'binaryType' | 'readyState' | 'bufferedAmount' | 'send' | 'close' | 'onopen' | 'onmessage' | 'onerror' | 'onclose'>
type Open = { session: LiveDesignSession; first: LiveWorkspace }

export class LiveDesignSession {
  private view: LiveWorkspace | null = null
  private listeners = new Set<() => void>()
  private queue = Promise.resolve()
  private queuedBytes = 0
  private closed = false
  private writing = false
  private mayRecoverDirty = false
  private pendingPresence: { point: { x: number; y: number } | null; selection: readonly string[] } | null = null
  private cancelPresence: (() => void) | null = null
  private initial: ((value: LiveWorkspace) => void) | null = null
  private rejectInitial: ((error: Error) => void) | null = null
  private cancelInitial: () => void

  private constructor(private readonly engine: LiveEngine, private readonly socket: Socket, hello: ArrayBuffer, signal: AbortSignal) {
    socket.binaryType = 'arraybuffer'
    this.cancelInitial = later(() => this.fence(new Error('Design collaboration did not connect')), CONNECT_DEADLINE)
    socket.onopen = () => {
      try { this.deliver([hello]) } catch { this.fence(new Error('Design collaboration handshake failed')) }
    }
    socket.onmessage = ({ data }) => this.receive(data)
    socket.onerror = () => this.fence(new Error('Design collaboration disconnected'))
    socket.onclose = () => this.fence(new Error('Design collaboration session closed'))
    signal.addEventListener('abort', this.dispose, { once: true })
  }

  static async connect(engine: LiveEngine, fileId: number, signal: AbortSignal, openSocket: (id: number) => Socket = openDesignFileSocket): Promise<Open> {
    const hello = await engine.liveHello()
    signal.throwIfAborted()
    const session = new LiveDesignSession(engine, openSocket(fileId), hello, signal)
    const first = await new Promise<LiveWorkspace>((resolve, reject) => {
      session.initial = resolve
      session.rejectInitial = reject
    })
    return { session, first }
  }

  getSnapshot = () => this.view

  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  private notify() {
    this.listeners.forEach((listener) => listener())
  }

  private deliver(frames: readonly ArrayBuffer[]) {
    for (const frame of frames) {
      if (this.socket.readyState !== OPEN || this.socket.bufferedAmount + frame.byteLength > MAX_BUFFERED) {
        throw new Error('Design collaboration buffer is full')
      }
      this.socket.send(frame)
    }
  }

  private receive(data: unknown) {
    if (this.closed) return
    if (!(data instanceof ArrayBuffer) || !data.byteLength || data.byteLength > MAX_INCOMING || this.queuedBytes + data.byteLength > MAX_QUEUED) {
      this.fence(new Error('Design collaboration sent an invalid frame'))
      return
    }
    const size = data.byteLength
    this.queuedBytes += size
    const handle = async () => {
      try {
        if (!this.closed) await this.apply(await this.engine.liveApply(data))
      } catch {
        this.fence(new Error('Design collaboration could not apply server changes'))
      } finally {
        this.queuedBytes -= size
      }
    }
    this.queue = this.queue.then(handle)
  }

  private async apply(update: DesignLiveUpdate): Promise<LiveWorkspace | null> {
    if (this.closed) return null
    if (update.state === 'fenced') {
      this.fence(new Error('Design collaboration requires a fresh session'))
      return null
    }
    this.mayRecoverDirty = update.pending
    this.deliver(update.frames)
    if (update.state !== 'live') return this.view
    const snapshot = update.snapshot ?? this.view?.snapshot
    if (!snapshot) throw new Error('Design collaboration did not open a document')
    const render = update.snapshot || !this.view ? await this.engine.render() : this.view.render
    if (this.closed) return null
    const current: LiveWorkspace = { snapshot, render, pending: update.pending, readOnly: update.readOnly, peers: update.peers, state: 'live' }
    this.view = current
    this.cancelInitial()
    this.initial?.(current)
    this.initial = null
    this.rejectInitial = null
    this.notify()
    return current
  }

  async run(action: DesignAction): Promise<DesignSnapshot | undefined> {
    if (!this.view || this.closed || this.writing || this.view.pending) return undefined
    if (action.op === 'undo' || action.op === 'redo' || (this.view.readOnly && action.op !== 'page.select')) return undefined
    this.writing = true
    let result: DesignSnapshot | undefined
    const handle = async () => {
      if (this.closed || this.view?.pending) return
      if (action.op === 'page.select') {
        result = await this.engine.run(action)
        const render = await this.engine.render()
        if (!this.closed && this.view) {
          this.view = { ...this.view, snapshot: result, render }
          this.notify()
        }
        return
      }
      const update = await this.engine.liveRun(action)
      try {
        result = (await this.apply(update))?.snapshot
      } catch (error) {
        this.fence(new Error('Design collaboration did not send the local edit'))
        throw error
      }
    }
    const done = this.queue.then(handle)
    this.queue = done.then(() => undefined, () => undefined)
    try { await done; return result } finally { this.writing = false }
  }

  presence = (point: { x: number; y: number } | null, selection: readonly string[]) => {
    if (this.closed || !this.view) return
    if (point && (Math.abs(point.x) > 1_000_000 || Math.abs(point.y) > 1_000_000)) return
    this.pendingPresence = { point, selection }
    if (this.cancelPresence) return
    this.cancelPresence = later(() => {
      this.cancelPresence = null
      const broadcast = async () => {
        if (this.closed || this.socket.readyState !== OPEN) return
        const update = this.pendingPresence
        this.pendingPresence = null
        if (!update) return
        try {
          const envelope = await this.engine.livePresence(update.point, update.selection)
          if (!this.closed) this.deliver(envelope.frames)
        } catch {
          this.fence(new Error('Design collaboration disconnected during presence update'))
        }
      }
      this.queue = this.queue.then(broadcast)
    }, 60)
  }

  private close() {
    if (this.closed) return false
    this.closed = true
    this.cancelInitial()
    this.cancelPresence?.()
    this.cancelPresence = null
    this.socket.onopen = null
    this.socket.onmessage = null
    this.socket.onerror = null
    this.socket.onclose = null
    if (this.socket.readyState < 2) this.socket.close(1000)
    return true
  }

  private fence(error: Error) {
    if (!this.close()) return
    this.rejectInitial?.(error)
    this.initial = null
    this.rejectInitial = null
    if (this.view) {
      this.view = { ...this.view, readOnly: true, peers: [], pending: this.view.pending || this.mayRecoverDirty, state: 'fenced' }
      this.notify()
    }
    void this.engine.liveFence().catch(() => undefined)
  }

  dispose = () => {
    this.fence(new Error('Design collaboration closed'))
    this.listeners.clear()
  }
}
