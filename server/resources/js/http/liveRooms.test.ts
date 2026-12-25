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

test('a room without a free seat tells the app so', async () => {
  const heard: unknown[] = []
  const rooms = createLiveRooms(async () => {
    throw new HttpResponseError('full', { status: 429, data: '', headers: {} })
  }, () => 'batch')
  rooms.connected('tab')

  rooms.join(gallery, (message) => heard.push(message))

  await vi.waitFor(() => expect(heard).toEqual([{ t: 'closed', room: { kind: 'file', id: '7' }, reason: 'full' }]))
  expect(rooms.wanted()).toBe(false)
})
