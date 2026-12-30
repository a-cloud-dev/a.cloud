import { HttpResponseError } from '@inertiajs/core'
import { expect, test, vi } from 'vitest'
import { createLiveRooms, withFreshToken } from './liveRooms'

const gallery = { plugin: 'gallery', digest: 'code', kind: 'file', id: '7' }
const joined = (member: string) => ({ t: 'joined', room: { kind: 'file', id: '7' }, member, version: 0, write: true, snapshot: null, ops: [] })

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

const REASONS: Readonly<Record<number, string>> = { 403: 'revoked', 404: 'revoked', 429: 'full' }
const PASSES = [408, 500, 502, 503, 504]
const REFUSALS = Array.from({ length: 100 }, (_, at) => 400 + at)

test.each([...REFUSALS, ...PASSES.filter((status) => status >= 500)])('no answer to coming back ends in silence: %i is told to the app or tried again', async (status) => {
  const heard: unknown[] = []
  const waits: number[] = []
  const { rooms, joins, again } = failing([200, status, status], waits)
  rooms.join(gallery, (message) => heard.push(message))
  rooms.receive(joined('me'))
  heard.length = 0

  rooms.connected('back')
  if (status === 429) {
    await vi.waitFor(() => expect(waits).toHaveLength(1))
    again()
  }

  if (PASSES.includes(status)) {
    await vi.waitFor(() => expect(waits).toHaveLength(1))
    again()
    await vi.waitFor(() => expect(joins).toHaveLength(3))
    expect(heard).toEqual([])
    return
  }
  await vi.waitFor(() => expect(heard).toEqual([{ t: 'closed', room: { kind: 'file', id: '7' }, reason: REASONS[status] ?? 'updated' }]))
  expect(rooms.wanted()).toBe(false)
})

test('a page without a connection tries again and tells the app nothing', async () => {
  const heard: unknown[] = []
  const waits: number[] = []
  const rooms = createLiveRooms(async () => Promise.reject(new Error('offline')), () => 'batch')
  rooms.onWake(() => {}, (_, ms) => (waits.push(ms), () => {}))
  rooms.connected('tab')

  rooms.join(gallery, (message) => heard.push(message))

  await vi.waitFor(() => expect(waits).toHaveLength(1))
  expect(heard).toEqual([])
})

const tokenRefused = () => new HttpResponseError('no', { status: 403, data: '', headers: { 'x-csrf-error': 'token-mismatch' } })

test('a page whose form token ran out fetches a new one and enters, and the app hears no refusal', async () => {
  const heard: unknown[] = []
  let hasToken = false
  const renew = vi.fn(async () => void (hasToken = true))
  const post = vi.fn(async () => (hasToken ? {} : Promise.reject(tokenRefused())))
  const rooms = createLiveRooms(withFreshToken(post, renew), () => 'batch')
  rooms.connected('tab')

  rooms.join(gallery, (message) => heard.push(message))

  await vi.waitFor(() => expect(post).toHaveBeenCalledTimes(2))
  expect(renew).toHaveBeenCalledOnce()
  expect(heard).toEqual([])
  expect(rooms.wanted()).toBe(true)
})

test('a new form token that is refused as well has the page loaded again, and is no withdrawn access', async () => {
  const heard: unknown[] = []
  const post = vi.fn(async () => Promise.reject(tokenRefused()))
  const rooms = createLiveRooms(withFreshToken(post, async () => undefined), () => 'batch')
  rooms.connected('tab')

  rooms.join(gallery, (message) => heard.push(message))

  await vi.waitFor(() => expect(heard).toEqual([{ t: 'closed', room: { kind: 'file', id: '7' }, reason: 'updated' }]))
  expect(post).toHaveBeenCalledTimes(2)
})

test('a new form token that cannot be had says nothing about access: without a connection the page tries again', async () => {
  const lost = withFreshToken(async () => Promise.reject(tokenRefused()), async () => Promise.reject(new Error('offline')))
  const missing = withFreshToken(async () => Promise.reject(tokenRefused()), async () => Promise.reject(new HttpResponseError('no', { status: 404, data: '', headers: {} })))

  await expect(lost('/join', {})).rejects.toThrow('offline')
  await expect(missing('/join', {})).rejects.toMatchObject({ response: { status: 403 } })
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
