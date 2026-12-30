import { afterEach, expect, test, vi } from 'vitest'
import { arrival, awaitArrival, carry, openTab, passed, take, type Carried } from './carried.ts'

const carried: Carried = { app: 'planner', message: { what: 'event', values: { title: 'Offer' } }, nodes: {}, from: { app: 'letters', name: 'Letters', address: '/apps/letters', icon: 'inbox' }, isTab: false }

const openedBy = (opener: unknown) => Object.defineProperty(window, 'opener', { value: opener, writable: true, configurable: true })

afterEach(() => {
  vi.restoreAllMocks()
  vi.useRealTimers()
  openedBy(null)
  window.name = ''
  take('')
})

test('it is taken once and only by the app it is for', () => {
  carry(carried, '/apps/planner/new')
  expect(take('planner')).toBe(carried)
  expect(take('planner')).toBeNull()
  carry(carried, '/apps/planner/new')
  expect(take('chat')).toBeNull()
  expect(take('planner')).toBeNull()
})

test('a visit elsewhere or a long wait drops it', () => {
  carry(carried, '/apps/planner/new')
  passed('/files', null)
  expect(take('planner')).toBeNull()

  vi.useFakeTimers({ toFake: ['performance'] })
  carry(carried, '/apps/planner/new')
  vi.advanceTimersByTime(31_000)
  expect(take('planner')).toBeNull()
})

test('a new tab gets it on asking, another window does not', async () => {
  const tab = { postMessage: vi.fn() }
  vi.spyOn(window, 'open').mockReturnValue(Object.assign(Object.create(window), tab))
  const opened = vi.mocked(window.open)
  expect(openTab('/apps/planner/new', Promise.resolve(carried))).toBe(true)
  const source: Window | null = opened.mock.results[0]?.value ?? null
  const ask = (from: Window | null, origin: string) => window.dispatchEvent(Object.defineProperty(new MessageEvent('message', { data: 'acloud:handover', origin }), 'source', { value: from }))

  ask(window, location.origin)
  ask(source, 'https://other.example')
  await Promise.resolve()
  expect(tab.postMessage).not.toHaveBeenCalled()
  ask(source, location.origin)
  await vi.waitFor(() => expect(tab.postMessage).toHaveBeenCalledWith({ ...carried, isTab: true }, location.origin))
  expect(String(opened.mock.calls[0]?.[0])).toBe('/apps/planner/new')
})

test('a tab opened for something else waits for nothing', () => {
  const opener = { postMessage: vi.fn() }
  openedBy(opener)
  awaitArrival('/apps/planner/new')
  expect(arrival()).toBeNull()
  expect(opener.postMessage).not.toHaveBeenCalled()
})

test('a tab opened to begin something takes it from its opener alone and lets go of it', async () => {
  const opener = { postMessage: vi.fn() }
  openedBy(opener)
  window.name = 'acloud-handover-1'
  awaitArrival('/apps/planner/new')
  const coming = arrival()
  const say = (source: unknown) => window.dispatchEvent(Object.defineProperty(new MessageEvent('message', { data: carried, origin: location.origin }), 'source', { value: source }))

  expect(opener.postMessage).toHaveBeenCalledWith('acloud:handover', location.origin)
  say(window)
  expect(arrival()).not.toBeNull()
  say(opener)
  await coming
  expect([window.opener, window.name, arrival()]).toEqual([null, '', null])
  expect(take('planner')).toEqual(carried)
})
