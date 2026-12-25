import { HttpResponseError } from '@inertiajs/core'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { follow, type Watching } from './changes'
import { createLiveRooms } from './liveRooms'

let pending: (() => void)[] = []
const later = (run: () => void) => {
  pending.push(run)
  return () => {}
}

class FakeSource {
  static CLOSED = 2
  static opened: FakeSource[] = []
  readyState = 1
  isClosed = false
  onmessage: ((event: { data: string }) => void) | null = null
  onerror: (() => void) | null = null
  constructor(readonly url: string) {
    FakeSource.opened.push(this)
  }
  close() {
    this.isClosed = true
  }
  say(only: string[]) {
    this.hear({ only })
  }
  hear(message: unknown) {
    this.onmessage?.({ data: JSON.stringify(message) })
  }
  addEventListener(_: string, listener: (event: { data: string }) => void) {
    this.hello = (name) => listener({ data: name })
  }
  hello: (name: string) => void = () => {}
}

const watching = (url: string, watches = true): Watching => ({ url, key: url, watches })
const noRooms = () => createLiveRooms(async () => ({}), () => 'batch')
const tab = (hidden: boolean) => {
  Object.defineProperty(document, 'hidden', { configurable: true, value: hidden })
  document.dispatchEvent(new Event('visibilitychange'))
}

beforeEach(() => {
  FakeSource.opened = []
  pending = []
  vi.stubGlobal('EventSource', FakeSource)
})
afterEach(async () => {
  tab(false)
  await new Promise<void>((resolve) => setTimeout(resolve, 0))
  vi.unstubAllGlobals()
})

test('changes that arrive while a reload runs become one further reload', async () => {
  const finish: (() => void)[] = []
  const reload = vi.fn((_: readonly string[] | null) => new Promise<void>((resolve) => finish.push(resolve)))
  follow(() => watching('/watch/1'), reload, later, noRooms())
  const [source] = FakeSource.opened

  source?.say(['notes'])
  source?.say(['count'])
  source?.say(['notes'])
  expect(reload.mock.calls).toEqual([[['notes']]])
  finish[0]?.()

  await vi.waitFor(() => expect(reload.mock.calls).toEqual([[['notes']], [['count', 'notes']]]))
})

test('a change without names loads everything, and leaving closes the connection', () => {
  const reload = vi.fn(() => Promise.resolve())
  const leave = follow(() => watching('/watch/1'), reload, later, noRooms())
  FakeSource.opened[0]?.say([])
  expect(reload).toHaveBeenCalledWith(null)

  leave()
  expect(FakeSource.opened[0]?.isClosed).toBe(true)
})

test('a refused address loads the page again and connects with the new one', async () => {
  let url = '/watch/old'
  const reload = vi.fn(async () => {
    url = '/watch/new'
  })
  follow(() => watching(url), reload, later, noRooms())
  const [source] = FakeSource.opened
  if (source) source.readyState = FakeSource.CLOSED

  source?.onerror?.()
  pending[0]?.()

  expect(reload).toHaveBeenCalledWith(null)
  await vi.waitFor(() => expect(FakeSource.opened.at(-1)?.url).toBe('/watch/new'))
})

test('six hidden tabs hold no connection, and one that is seen again catches up', () => {
  const reload = vi.fn(() => Promise.resolve())
  const leave = Array.from({ length: 6 }, () => follow(() => watching('/watch/six'), reload, later, noRooms()))

  const six = () => FakeSource.opened.filter((source) => source.url === '/watch/six')

  tab(true)
  expect(six().every((source) => source.isClosed)).toBe(true)
  tab(false)

  return vi.waitFor(() => {
    expect(six().filter((source) => !source.isClosed)).toHaveLength(6)
    expect(reload).toHaveBeenCalledWith(null)
    leave.forEach((stop) => stop())
  })
})

test('a room connects a page that watches nothing and rejoins after what it has seen', async () => {
  const sent: [string, Record<string, unknown>][] = []
  const rooms = createLiveRooms(async (url, body) => void sent.push([url, body]), () => 'batch')
  follow(() => watching('/watch/1', false), vi.fn(), later, rooms)
  expect(FakeSource.opened).toHaveLength(0)

  const heard: string[] = []
  rooms.join({ plugin: 'gallery', digest: 'code', kind: 'file', id: '7' }, (message) => heard.push(message.t))
  const [source] = FakeSource.opened
  source?.hello('first')
  source?.hear({ t: 'ops', room: { kind: 'file', id: '7' }, ops: [{ seq: 3, by: '1', batch: 'b', data: 'a' }] })
  source?.hello('second')

  await vi.waitFor(() => expect(sent).toHaveLength(2))
  expect(sent[1]).toEqual(['/apps/gallery/live/file/7/join', { stream: 'second', digest: 'code', after: 3 }])
  expect(heard).toEqual(['ops'])
})

test('a batch that got no answer is sent again under its name, a new one under another', async () => {
  const names: unknown[] = []
  let isLost = true
  let count = 0
  const rooms = createLiveRooms(
    async (url, body) => {
      if (!url.endsWith('/ops')) return {}
      names.push(body.batch)
      if (isLost) throw new Error('offline')
      return { outcome: 'stored', version: 1 }
    },
    () => `batch${(count += 1)}`,
  )
  const room = rooms.join({ plugin: 'gallery', digest: 'code', kind: 'file', id: '7' }, () => {})
  rooms.receive({ t: 'joined', room: { kind: 'file', id: '7' }, member: 'me', version: 0, write: true, snapshot: null, ops: [] })

  await expect(room.send(0, ['a'])).rejects.toThrow('offline')
  isLost = false
  await room.send(0, ['a'])
  await room.send(1, ['a'])

  expect(names).toEqual(['batch1', 'batch1', 'batch2'])
})

test('words sent while the page closes go out at once under the name of the member', () => {
  const beacons: [string, object][] = []
  const rooms = createLiveRooms(async () => ({}), () => 'batch', (url, body) => beacons.push([url, body]))
  const room = rooms.join({ plugin: 'gallery', digest: 'code', kind: 'file', id: '7' }, () => {})
  room.hurry(0, ['a'], 'last')
  rooms.receive({ t: 'joined', room: { kind: 'file', id: '7' }, member: 'me', version: 0, write: true, snapshot: null, ops: [] })

  room.hurry(3, ['a'], 'last')

  expect(beacons).toEqual([['/apps/gallery/live/file/7/ops', { after: 3, batch: 'last', ops: ['a'], member: 'me' }]])
})

test('a seat whose person is already back leaves for itself only', async () => {
  const left: unknown[] = []
  const rooms = createLiveRooms(async (url, body) => (url.endsWith('/leave') ? left.push(body.member) : {}), () => 'batch')
  const name = { plugin: 'gallery', digest: 'code', kind: 'file', id: '7' }
  const joined = (member: string) => rooms.receive({ t: 'joined', room: { kind: 'file', id: '7' }, member, version: 0, write: true, snapshot: null, ops: [] })
  const first = rooms.join(name, () => {})
  joined('first')
  rooms.join(name, () => {})
  joined('second')

  first.leave()

  await vi.waitFor(() => expect(left).toEqual(['first']))
  expect(rooms.wanted()).toBe(true)
})

const gallery = { plugin: 'gallery', digest: 'code', kind: 'file', id: '7' }
const joined = (member: string) => ({ t: 'joined', room: { kind: 'file', id: '7' }, member, version: 0, write: true, snapshot: null, ops: [] })

test('the stream stays open for somebody who leaves the page and still sends', async () => {
  const sent: string[] = []
  const rooms = createLiveRooms(async (url) => sent.push(url.split('/').at(-1) ?? ''), () => 'batch')
  const stop = follow(() => watching('/watch/room', false), async () => undefined, later, rooms)
  const room = rooms.join(gallery, () => {})
  const [source] = FakeSource.opened
  source?.hello('first')
  source?.hear(joined('me'))

  stop()
  expect(source?.isClosed).toBe(false)

  room.leave()
  await vi.waitFor(() => expect(source?.isClosed).toBe(true))
  expect(sent.at(-1)).toBe('leave')
})

test('a stream that ends late does not take the seats of the next page', async () => {
  const sent: unknown[] = []
  const rooms = createLiveRooms(async (url, body) => (url.endsWith('/join') ? sent.push(body.stream) : {}), () => 'batch')
  const stop = follow(() => watching('/watch/old', false), async () => undefined, later, rooms)
  const leaving = rooms.join(gallery, () => {})
  const [old] = FakeSource.opened
  old?.hello('old')
  old?.hear(joined('me'))
  stop()
  const end = follow(() => watching('/watch/new', false), async () => undefined, later, rooms)
  FakeSource.opened[1]?.hello('new')

  leaving.leave()
  await vi.waitFor(() => expect(old?.isClosed).toBe(true))
  rooms.join(gallery, () => {})

  expect(sent).toEqual(['old', 'new', 'new'])
  end()
})

test('a hidden tab keeps the stream while it is in a room, and closes it when it is in none', () => {
  const rooms = noRooms()
  const end = follow(() => watching('/watch/room', false), async () => undefined, later, rooms)
  const room = rooms.join(gallery, () => {})
  const [source] = FakeSource.opened

  tab(true)
  pending.forEach((run) => run())
  expect(source?.isClosed).toBe(false)

  room.leave()
  tab(true)
  expect(source?.isClosed).toBe(true)
  end()
})

test('a hidden tab in a room comes back with a new address when its old one is refused', async () => {
  let url = '/watch/hour'
  const rooms = noRooms()
  const load = async () => {
    url = '/watch/next'
  }
  const end = follow(() => watching(url, false), load, later, rooms)
  rooms.join(gallery, () => {})
  const [source] = FakeSource.opened
  tab(true)
  if (source) source.readyState = FakeSource.CLOSED

  source?.onerror?.()
  pending.forEach((run) => run())

  await vi.waitFor(() => expect(FakeSource.opened.at(-1)?.url).toBe('/watch/next'))
  end()
})

test('a page that is asked says it is still there, without telling the app', async () => {
  const sent: [string, object][] = []
  const heard: string[] = []
  const rooms = createLiveRooms(async (url, body) => void sent.push([url, body]), () => 'batch')
  rooms.join(gallery, (message) => heard.push(message.t))
  rooms.receive(joined('me'))

  rooms.receive({ t: 'ask', room: { kind: 'file', id: '7' } })

  await vi.waitFor(() => expect(sent).toEqual([['/apps/gallery/live/file/7/presence', { member: 'me' }]]))
  expect(heard).toEqual(['joined'])
})

test('a page whose seat is gone when it is asked takes a new one', async () => {
  const sent: string[] = []
  const rooms = createLiveRooms(async (url) => {
    sent.push(url.split('/').at(-1) ?? '')
    if (url.endsWith('/presence')) throw new HttpResponseError('gone', { status: 410, data: '', headers: {} })
  }, () => 'batch')
  rooms.connected('tab')
  rooms.join(gallery, () => {})
  rooms.receive(joined('lost'))

  rooms.receive({ t: 'ask', room: { kind: 'file', id: '7' } })

  await vi.waitFor(() => expect(sent).toEqual(['join', 'presence', 'join']))
})
