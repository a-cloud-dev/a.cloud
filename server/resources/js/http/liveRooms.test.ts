import { HttpResponseError } from '@inertiajs/core'
import { expect, test, vi } from 'vitest'
import { createLiveRooms } from './liveRooms'

const gallery = { plugin: 'gallery', digest: 'code', kind: 'file', id: '7' }
const joined = (member: string) => ({ t: 'joined', room: { kind: 'file', id: '7' }, member, version: 0, write: true, snapshot: null, ops: [] })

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

test('a page that left a room answers nothing when it is asked, and the app hears nothing', async () => {
  const sent: string[] = []
  const heard: string[] = []
  const rooms = createLiveRooms(async (url) => void sent.push(url.split('/').at(-1) ?? ''), () => 'batch')
  const room = rooms.join(gallery, (message) => heard.push(message.t))
  rooms.receive(joined('me'))
  room.leave()

  rooms.receive({ t: 'ask', room: { kind: 'file', id: '7' } })

  await vi.waitFor(() => expect(sent).toEqual(['leave']))
  expect(heard).toEqual(['joined'])
})

test('a room that may no longer be entered closes for the app', async () => {
  const heard: unknown[] = []
  const rooms = createLiveRooms(async () => {
    throw new HttpResponseError('no', { status: 403, data: '', headers: {} })
  }, () => 'batch')
  rooms.connected('tab')

  rooms.join(gallery, (message) => heard.push(message))

  await vi.waitFor(() => expect(heard).toEqual([{ t: 'closed', room: { kind: 'file', id: '7' }, reason: 'revoked' }]))
})

const failing = (statuses: number[], waits: number[]) => {
  const pending: (() => void)[] = []
  const joins: number[] = []
  const rooms = createLiveRooms(
    async () => {
      const status = statuses[joins.length] ?? 200
      joins.push(status)
      if (status !== 200) throw new HttpResponseError('no', { status, data: '', headers: {} })
    },
    () => 'batch',
  )
  const timer = (run: () => void, ms: number) => {
    waits.push(ms)
    pending.push(run)
    return () => {}
  }
  rooms.onWake(() => {}, timer)
  rooms.connected('tab')
  return { rooms, joins, again: () => pending.shift()?.() }
}

test('a page that comes back after its app was updated hears it and does not try again', async () => {
  const heard: unknown[] = []
  const waits: number[] = []
  const { rooms, joins } = failing([200, 409], waits)
  rooms.join(gallery, (message) => heard.push(message))
  rooms.receive(joined('me'))
  heard.length = 0

  rooms.disconnected('tab')
  rooms.connected('back')
  await vi.waitFor(() => expect(heard).toEqual([{ t: 'closed', room: { kind: 'file', id: '7' }, reason: 'updated' }]))
  rooms.connected('again')

  expect(joins).toEqual([200, 409])
  expect(waits).toEqual([])
  expect(rooms.wanted()).toBe(false)
})

test('a room without a free seat is tried once more when lost seats are free again, then the app is told', async () => {
  const heard: unknown[] = []
  const waits: number[] = []
  const { rooms, joins, again } = failing([429, 429], waits)
  rooms.join(gallery, (message) => heard.push(message))
  await vi.waitFor(() => expect(waits).toHaveLength(1))
  expect(waits[0]).toBeGreaterThan(45_000)
  expect(heard).toEqual([])

  again()

  await vi.waitFor(() => expect(heard).toEqual([{ t: 'closed', room: { kind: 'file', id: '7' }, reason: 'full' }]))
  expect(joins).toHaveLength(2)
  expect(rooms.wanted()).toBe(false)
})

test('a seat the stream could not give is tried for once more too', async () => {
  const heard: unknown[] = []
  const waits: number[] = []
  const { rooms, joins, again } = failing([], waits)
  rooms.join(gallery, (message) => heard.push(message))
  const full = { t: 'closed', room: { kind: 'file', id: '7' }, reason: 'full' }

  rooms.receive(full)
  expect(heard).toEqual([])
  again()

  expect(joins).toHaveLength(2)
  rooms.receive(full)
  expect(heard).toEqual([full])
})

test('a server that cannot say yes or no is asked again, later each time, and the app is not told of a refusal', async () => {
  const heard: string[] = []
  const waits: number[] = []
  const { rooms, joins, again } = failing([503, 503, 500], waits)
  rooms.join(gallery, (message) => heard.push(message.t))
  for (const tried of [1, 2, 3]) {
    await vi.waitFor(() => expect(waits).toHaveLength(tried))
    again()
  }

  await vi.waitFor(() => expect(joins).toEqual([503, 503, 500, 200]))
  rooms.receive(joined('me'))
  expect(heard).toEqual(['joined'])
  waits.forEach((ms, tried) => {
    expect(ms).toBeGreaterThanOrEqual(2_000 * (tried + 1))
    expect(ms).toBeLessThanOrEqual(20_000 * (tried + 1))
  })
})

test('a room that was left is not asked for again', async () => {
  const waits: number[] = []
  const { rooms, joins, again } = failing([503], waits)
  const room = rooms.join(gallery, () => {})
  await vi.waitFor(() => expect(waits).toHaveLength(1))

  room.leave()
  again()

  expect(joins).toEqual([503])
})

test('a room whose name is a way up stays among the rooms of its app', async () => {
  const asked: string[] = []
  const rooms = createLiveRooms(
    async (url) => (asked.push(new URL(url, 'http://local').pathname), {}),
    () => 'batch',
  )
  rooms.connected('stream')

  rooms.join({ plugin: 'gallery', digest: 'code', kind: '..', id: '..' }, () => {})
  await Promise.resolve()

  expect(asked).toEqual(['/apps/gallery/live/-/-/join'])
})
