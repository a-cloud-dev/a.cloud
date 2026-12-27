import { expect, test } from 'vitest'
import { createLiveRooms } from '@/http/liveRooms'
import { surfaceRooms } from './rooms.ts'

const ROOM = { kind: 'file', id: '7' }

function seated(answer: () => Promise<unknown>) {
  const beacons: unknown[] = []
  const live = createLiveRooms(async (url) => (url.endsWith('/ops') ? answer() : {}), () => 'batch', (_, body) => beacons.push(body))
  const rooms = surfaceRooms(live, 'office', 'code')
  return { beacons, rooms, live, act: (op: 'join' | 'send' | 'last' | 'leave', data: unknown = null) => rooms.act(op, 'file', '7', data, () => undefined), sit: () => live.receive({ t: 'joined', room: ROOM, member: 'me', version: 3, write: true, snapshot: null, ops: [] }) }
}

test('what the cloud has not answered yet goes out once more under the same name when the page ends', async () => {
  const { beacons, act, sit } = seated(() => new Promise(() => undefined))
  await act('join')
  sit()
  void act('send', { after: 3, ops: ['last words'], batch: 'b1' })

  window.dispatchEvent(new Event('pagehide'))

  expect(beacons).toEqual([{ after: 3, ops: ['last words'], batch: 'b1', member: 'me' }])
})

test('what is stored or left does not go out again, what failed does', async () => {
  let isLost = false
  const { beacons, act, sit, rooms } = seated(async () => {
    if (isLost) throw new Error('offline')
    return { outcome: 'stored', version: 4 }
  })
  await act('join')
  sit()
  await act('send', { after: 3, ops: ['kept'], batch: 'b1' })
  window.dispatchEvent(new Event('pagehide'))
  expect(beacons).toEqual([])

  isLost = true
  await expect(act('send', { after: 4, ops: ['tried'], batch: 'b2' })).rejects.toThrow('offline')
  window.dispatchEvent(new Event('pagehide'))
  expect(beacons.length).toBe(1)
  rooms.leaveAll()
  window.dispatchEvent(new Event('pagehide'))
  expect(beacons.length).toBe(1)
})

test('what the app still holds goes out behind the unanswered bundle, whichever of them arrives first', async () => {
  const { beacons, act, sit } = seated(() => new Promise(() => undefined))
  await act('join')
  sit()
  void act('send', { after: 3, ops: ['under way'], batch: 'b1' })
  await act('last', ['older'])
  await act('last', ['newer'])

  window.dispatchEvent(new Event('pagehide'))

  expect(beacons).toEqual([
    { after: 3, ops: ['under way', 'newer'], batch: 'b1', member: 'me' },
    { after: 4, ops: ['newer'], batch: expect.any(String), member: 'me' },
  ])
})

test('with nothing under way it follows what the page saw last, and the next bundle or an empty one takes it back', async () => {
  const { beacons, live, act, sit } = seated(async () => ({ outcome: 'stored', version: 4 }))
  const end = () => window.dispatchEvent(new Event('pagehide'))
  await act('join')
  sit()
  await act('send', { after: 3, ops: ['a'], batch: 'b1' })
  await act('last', ['mine'])
  end()
  live.receive({ t: 'ops', room: ROOM, ops: [{ seq: 5, by: '2', batch: 'x', data: 'theirs' }] })
  end()
  expect(beacons).toMatchObject([{ after: 4, ops: ['mine'] }, { after: 5, ops: ['mine'] }])

  await act('last', [])
  end()
  await act('last', ['again'])
  await act('send', { after: 5, ops: ['again'], batch: 'b2' })
  end()
  expect(beacons.length).toBe(2)
})

test('nobody can leave last words in a room that was not joined', async () => {
  const { act } = seated(async () => ({}))
  await expect(act('last', ['x'])).rejects.toThrow('the room was not joined')
})

test('too much to hold does not cost the bundle under way its last chance', async () => {
  const { beacons, act, sit, rooms } = seated(() => new Promise(() => undefined))
  await act('join')
  sit()
  void act('send', { after: 3, ops: ['under way'], batch: 'b1' })
  await act('last', ['x'.repeat(40_000)])
  window.dispatchEvent(new Event('pagehide'))
  expect(beacons).toMatchObject([{ after: 3, ops: ['under way'], batch: 'b1' }])
  rooms.leaveAll()
})

const asksOnClosing = () => !window.dispatchEvent(new Event('beforeunload', { cancelable: true }))

test('what is too much to go out while closing makes the browser ask, until it is sent or taken back', async () => {
  const { act, sit, rooms } = seated(async () => ({ outcome: 'stored', version: 4 }))
  await act('join')
  sit()
  await act('last', ['short'])
  expect(asksOnClosing()).toBe(false)

  await act('last', ['x'.repeat(70_000)])
  expect(asksOnClosing()).toBe(true)
  await act('last', [])
  expect(asksOnClosing()).toBe(false)

  await act('last', ['x'.repeat(70_000)])
  await act('send', { after: 3, ops: ['x'.repeat(70_000)], batch: 'b1' })
  expect(asksOnClosing()).toBe(false)

  await act('last', ['x'.repeat(70_000)])
  rooms.leaveAll()
  expect(asksOnClosing()).toBe(false)
})

test('a bundle under way that is too much for closing makes the browser ask', async () => {
  const { act, sit, rooms } = seated(() => new Promise(() => undefined))
  await act('join')
  sit()
  void act('send', { after: 3, ops: ['x'.repeat(70_000)], batch: 'b1' })
  expect(asksOnClosing()).toBe(true)
  rooms.leaveAll()
})

test('the limit is that of the browser, which counts bytes and not letters', async () => {
  const { beacons, act, sit, rooms } = seated(async () => ({}))
  await act('join')
  sit()
  await act('last', ['ж'.repeat(40_000)])
  expect(asksOnClosing()).toBe(true)
  window.dispatchEvent(new Event('pagehide'))
  expect(beacons).toEqual([])
  rooms.leaveAll()
})
