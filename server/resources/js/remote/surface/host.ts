import type { Json } from '@a-cloud/ui/protocol'
import * as v from 'valibot'
import { MESSAGES_PER_SECOND, SURFACE_CALLS_AT_ONCE } from '../limits.ts'
import type { SurfaceTheme } from '@/ui/dom/surfaceEnvironment'
import type { RoomMessage } from '@/http/liveRooms'
import { StoreRefused } from '../host/device/refused.ts'
import type { StoreOp } from '../host/device/store.ts'
import type { FontEntry, FontWanted } from './fontFaces.ts'
import type { FontPart } from './sharedFonts.ts'
import { frameMessage, type DialogAsked, type EmojiAsked, type FrameMessage, type MenuAsked, type Stood, type SurfaceStart } from './protocol.ts'

export type LiveOp = Extract<FrameMessage, { t: 'live' }>['op']

export type SurfaceHandlers = {
  send: (type: string, data: Json) => void
  ask: (asked: MenuAsked | EmojiAsked | DialogAsked) => Promise<unknown>
  shortcut: (key: string) => void
  coreKey: (key: string) => void
  typed: (letter: string) => void
  read: (name: string) => Promise<ArrayBuffer>
  preview: (name: string, size: number) => Promise<Blob | null>
  upload: (name: string, blob: Blob) => Promise<string>
  fontList: () => Promise<FontEntry[]>
  font: (wanted: FontWanted) => Promise<FontPart[] | null>
  open: (address: string) => Promise<void>
  download: (name: string, blob?: Blob) => Promise<void>
  started: () => void
  painted: () => void
  writing: () => void
  left: () => void
  stood: (places: Stood) => void
  scrolled: (away: boolean) => void
  height: (pixels: number) => void
  live: (op: LiveOp, kind: string, room: string, data: unknown, tell: (message: RoomMessage) => void) => Promise<unknown>
  store: (op: StoreOp, data: unknown) => Promise<unknown>
  fail: (reason: string) => void
}

type Port = Pick<MessagePort, 'postMessage' | 'close' | 'onmessage'>

const WINDOW_MS = 1000

function transferable(value: unknown): ArrayBuffer[] {
  const parts: unknown[] = Array.isArray(value) ? value.map((part: { bytes?: unknown } | null) => part?.bytes) : [value]
  return parts.filter((part) => part instanceof ArrayBuffer)
}

export function createSurfaceHost(port: Port, handlers: SurfaceHandlers) {
  let windowStart = 0
  let inWindow = 0
  let pending = 0
  let closed = false

  const post = (message: object, transfer: Transferable[] = []) => {
    if (!closed) port.postMessage(message, transfer)
  }

  const close = () => {
    closed = true
    port.close()
  }

  const fail = (reason: string) => {
    close()
    handlers.fail(reason)
  }

  const flooded = () => {
    const now = performance.now()
    if (now - windowStart > WINDOW_MS) {
      windowStart = now
      inWindow = 0
    }
    inWindow += 1
    return inWindow > MESSAGES_PER_SECOND
  }

  const reply = (id: number, work: () => Promise<unknown>): Promise<void> =>
    work()
      .then((value) => post({ t: 'reply', id, value }, transferable(value)))
      .catch((cause: unknown) => post({ t: 'reply', id, error: cause instanceof Error ? cause.message : String(cause), ...(cause instanceof StoreRefused ? { code: cause.code } : {}) }))

  const answer = (id: number, work: () => Promise<unknown>) => {
    if (pending >= SURFACE_CALLS_AT_ONCE) return post({ t: 'reply', id, error: 'too many requests at once' })
    pending += 1
    void reply(id, work).finally(() => (pending -= 1))
  }

  const receive = (message: FrameMessage) => {
    switch (message.t) {
      case 'send':
        return handlers.send(message.type, message.data)
      case 'menu':
      case 'emoji':
      case 'dialog':
        return answer(message.id, () => handlers.ask(message))
      case 'shortcut':
        return handlers.shortcut(message.key)
      case 'coreKey':
        return handlers.coreKey(message.key)
      case 'typed':
        return handlers.typed(message.letter)
      case 'read':
        return answer(message.id, () => handlers.read(message.name))
      case 'preview':
        return void reply(message.id, () => handlers.preview(message.name, message.size))
      case 'fontList':
        return answer(message.id, () => handlers.fontList())
      case 'font':
        return answer(message.id, () => handlers.font(message))
      case 'upload':
        return answer(message.id, () => handlers.upload(message.name, message.blob))
      case 'open':
        return answer(message.id, () => handlers.open(message.address))
      case 'download':
        return answer(message.id, () => handlers.download(message.name, message.blob))
      case 'live':
        return answer(message.id, () =>
          handlers.live(message.op, message.kind, message.room, message.data, (heard) => post({ t: 'live', kind: message.kind, room: message.room, message: heard })),
        )
      case 'store': {
        const { id, op, data } = message
        if (op === 'lock' || op === 'unlock') return void reply(id, () => handlers.store(op, data))
        return answer(id, () => handlers.store(op, data))
      }
      case 'started':
        return handlers.started()
      case 'painted':
        return handlers.painted()
      case 'writing':
        return handlers.writing()
      case 'left':
        return handlers.left()
      case 'stood':
        return handlers.stood(message.stood)
      case 'height':
        return handlers.height(message.height)
      case 'scrolled':
        return handlers.scrolled(message.away)
      case 'error':
        return fail(message.message)
      case 'ready':
        return undefined
    }
  }

  port.onmessage = ({ data }: MessageEvent) => {
    if (closed) return
    if (flooded()) return fail('too many messages')
    const parsed = v.safeParse(frameMessage, data)
    if (!parsed.success) return fail('a message the surface may not send')
    receive(parsed.output)
  }

  return {
    data: (data: Json) => post({ t: 'data', data }),
    files: (files: string[]) => post({ t: 'files', files }),
    theme: (theme: SurfaceTheme) => post({ t: 'theme', theme }),
    message: (type: string, data: Json) => post({ t: 'message', type, data }),
    focus: () => post({ t: 'focus' }),
    stayed: () => post({ t: 'stayed' }),
    foot: (px: number) => post({ t: 'foot', px }),
    close,
  }
}

export type SurfaceHost = ReturnType<typeof createSurfaceHost>

export function openSurface(frame: Window, start: SurfaceStart, handlers: SurfaceHandlers): SurfaceHost {
  const channel = new MessageChannel()
  const host = createSurfaceHost(channel.port1, handlers)
  frame.postMessage(start, '*', [channel.port2])
  return host
}
