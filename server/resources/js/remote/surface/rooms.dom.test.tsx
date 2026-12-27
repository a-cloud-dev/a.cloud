import { expect, test } from 'vitest'
import { createLiveRooms } from '@/http/liveRooms'
import { surfaceRooms } from './rooms.ts'

const ROOM = { kind: 'file', id: '7' }

function seated(answer: () => Promise<unknown>) {
  const beacons: unknown[] = []
  const live = createLiveRooms(async (url) => (url.endsWith('/ops') ? answer() : {}), () => 'batch', (_, body) => beacons.push(body))
  const rooms = surfaceRooms(live, 'office', 'code')
  return { beacons, rooms, act: (op: 'join' | 'send' | 'leave', data: unknown = null) => rooms.act(op, 'file', '7', data, () => undefined), sit: () => live.receive({ t: 'joined', room: ROOM, member: 'me', version: 3, write: true, snapshot: null, ops: [] }) }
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
