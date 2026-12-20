import { describe, expect, it, vi } from 'vitest'
import { LiveDesignSession } from './LiveDesignSession'
import { designFileSocketUrl } from '@/http/designFileSocket'
import type { DesignLiveUpdate } from './engineClient'
import type { DesignSnapshot } from './model'

class SocketFixture {
  binaryType: BinaryType = 'blob'
  readyState = 0
  bufferedAmount = 0
  readonly send = vi.fn()
  readonly close = vi.fn()
  onopen: ((event: Event) => void) | null = null
  onmessage: ((event: MessageEvent) => void) | null = null
  onerror: ((event: Event) => void) | null = null
  onclose: ((event: CloseEvent) => void) | null = null

  open() {
    this.readyState = 1
    this.onopen?.(new Event('open'))
  }

  receive(bytes: unknown) {
    this.onmessage?.(new MessageEvent('message', { data: bytes }))
  }
}

const snapshot: DesignSnapshot = { name: 'Board', pageId: 'p', pages: [{ id: 'p', name: 'Page' }], layers: [], issues: [] }
const wire = (n: number) => new Uint8Array([n]).buffer
const update = (patch: Partial<DesignLiveUpdate> = {}): DesignLiveUpdate => ({
  snapshot, readOnly: false, state: 'live', pending: false, frames: [], peers: [], ...patch,
})
const action = { op: 'rectangle.create', args: { width: 40, height: 20 } } as const

async function start(readOnly = false) {
  const socket = new SocketFixture()
  const abort = new AbortController()
  const engine = {
    liveHello: vi.fn(async () => wire(10)),
    liveApply: vi.fn(async () => update({ readOnly, frames: [wire(11)] })),
    liveRun: vi.fn(async () => update({ pending: true, frames: [wire(12)] })),
    livePresence: vi.fn(async () => update({ frames: [wire(13)] })),
    liveFence: vi.fn(async () => update({ readOnly: true, state: 'fenced' })),
    run: vi.fn(async () => snapshot),
    render: vi.fn(async () => ({ url: 'blob:design-test', x: 0, y: 0, width: 40, height: 20 })),
  }
  const open = vi.fn(() => socket)
  const pending = LiveDesignSession.connect(engine, 83, abort.signal, open)
  await vi.waitFor(() => expect(open).toHaveBeenCalledWith(83))
  socket.open()
  expect(socket.send).toHaveBeenCalledWith(wire(10))
  socket.receive(wire(20))
  const { session, first } = await pending
  expect(first.readOnly).toBe(readOnly)
  return { socket, abort, engine, session }
}

describe('native Design live session', () => {
  it('derives only the current authenticated file socket URL', () => {
    expect(designFileSocketUrl(83, 'https://cloud.example')).toBe('wss://cloud.example/files/83/design-live')
    expect(designFileSocketUrl(83, 'http://localhost:9000')).toBe('ws://localhost:9000/files/83/design-live')
    expect(() => designFileSocketUrl(-1, 'https://cloud.example')).toThrow()
  })

  it('holds a new mutation until the authority confirms the first one', async () => {
    const { socket, engine, session, abort } = await start()
    try {
      expect(socket.send).toHaveBeenCalledWith(wire(11))
      await session.run(action)
      expect(socket.send).toHaveBeenCalledWith(wire(12))
      expect(session.getSnapshot()?.pending).toBe(true)
      await expect(session.run(action)).resolves.toBeUndefined()
      expect(engine.liveRun).toHaveBeenCalledOnce()
      engine.liveApply.mockResolvedValueOnce(update())
      socket.receive(wire(21))
      await vi.waitFor(() => expect(session.getSnapshot()?.pending).toBe(false))
    } finally { abort.abort() }
  })

  it('keeps unsynced warning after the socket breaks, without an unprotected save fallback', async () => {
    const { socket, engine, session, abort } = await start()
    try {
      await session.run(action)
      socket.onerror?.(new Event('error'))
      expect(session.getSnapshot()).toMatchObject({ state: 'fenced', pending: true, readOnly: true })
      await expect(session.run(action)).resolves.toBeUndefined()
      expect(engine.liveRun).toHaveBeenCalledOnce()
      expect(engine.liveFence).toHaveBeenCalledOnce()
    } finally { abort.abort() }
  })

  it('coalesces presence frames without treating them as durable edits', async () => {
    const { engine, socket, session, abort } = await start()
    try {
      session.presence({ x: 1, y: 1 }, ['old'])
      session.presence({ x: 2, y: 2 }, ['latest'])
      await vi.waitFor(() => expect(engine.livePresence).toHaveBeenCalledWith({ x: 2, y: 2 }, ['latest']))
      expect(engine.livePresence).toHaveBeenCalledOnce()
      expect(socket.send).toHaveBeenCalledWith(wire(13))
      expect(session.getSnapshot()?.pending).toBe(false)
    } finally { abort.abort() }
  })

  it('surfaces a peer cursor without replacing or rasterizing the current document', async () => {
    const { engine, socket, session, abort } = await start()
    try {
      engine.render.mockClear()
      const peers = [{ id: 2, name: 'Design Teammate', color: '#536fed', cursor: { pageId: 'p', x: 23, y: 41 } }]
      engine.liveApply.mockResolvedValueOnce(update({ snapshot: undefined, peers }))
      socket.receive(wire(21))
      await vi.waitFor(() => expect(session.getSnapshot()?.peers).toEqual(peers))
      expect(session.getSnapshot()?.snapshot).toBe(snapshot)
      expect(engine.render).not.toHaveBeenCalled()
      expect(session.getSnapshot()?.pending).toBe(false)
    } finally { abort.abort() }
  })

  it('does not send writes for a read-only peer, while local page selection still works', async () => {
    const { engine, session, abort } = await start(true)
    try {
      await expect(session.run(action)).resolves.toBeUndefined()
      await expect(session.run({ op: 'page.select', args: { id: 'p' } })).resolves.toBe(snapshot)
      expect(engine.liveRun).not.toHaveBeenCalled()
      expect(engine.run).toHaveBeenCalledWith({ op: 'page.select', args: { id: 'p' } })
    } finally { abort.abort() }
  })
})
