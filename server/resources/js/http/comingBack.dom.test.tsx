import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { follow } from './changes'
import { FakeSource } from './fakeSource'
import { createLiveRooms } from './liveRooms'

let pending: (() => void)[] = []

beforeEach(() => {
  FakeSource.opened = []
  pending = []
  vi.stubGlobal('EventSource', FakeSource)
})
afterEach(() => vi.unstubAllGlobals())

function paused() {
  const waits: number[] = []
  const load = vi.fn(async () => undefined)
  const wait = (run: () => void, ms: number) => {
    waits.push(ms)
    pending.push(run)
    return () => {}
  }
  const end = follow(() => ({ url: '/watch/drawn', key: 'drawn', watches: true }), load, wait, createLiveRooms(async () => ({}), () => 'batch'))
  const newest = () => FakeSource.opened.at(-1)
  const again = () => pending.shift()?.()
  return { waits, load, end, newest, again }
}

test('a page that is asked to come later does so at the address it was given and loads nothing', () => {
  const { waits, load, end, newest, again } = paused()
  newest()?.hello('first')

  newest()?.pause('/watch/even')
  expect(newest()?.isClosed).toBe(true)
  again()

  expect(newest()?.url).toBe('/watch/even')
  expect(waits[0]).toBeGreaterThanOrEqual(2_000)
  expect(waits[0]).toBeLessThanOrEqual(20_000)
  expect(load).not.toHaveBeenCalled()
  end()
})

test('a hundred pages asked to come later are spread over eighteen seconds', () => {
  const all = Array.from({ length: 100 }, paused)

  FakeSource.opened.slice().forEach((source) => source.pause('/watch/even'))

  const waits = all.flatMap((one) => one.waits)
  expect(waits).toHaveLength(100)
  expect(new Set(waits.map((ms) => Math.floor(ms / 2_000))).size).toBeGreaterThan(5)
  all.forEach(({ end }) => end())
})

test('a server that stays away is asked later each time, and only after several times is the page loaded', async () => {
  const { waits, load, end, newest, again } = paused()
  newest()?.pause('/watch/even')
  for (let tried = 0; tried < 4; tried += 1) {
    again()
    newest()?.refuse()
  }
  expect(load).not.toHaveBeenCalled()
  waits.forEach((ms, tried) => expect(ms).toBeGreaterThanOrEqual(2_000 * Math.min(tried + 1, 3)))

  again()
  newest()?.refuse()
  again()

  expect(load).toHaveBeenCalledTimes(1)
  await vi.waitFor(() => expect(newest()?.url).toBe('/watch/drawn'))
  end()
})

test('one window too many waits a minute and loads nothing', () => {
  const { waits, load, end, newest, again } = paused()

  for (let tried = 0; tried < 8; tried += 1) {
    newest()?.pause('/watch/busy', true)
    again()
  }

  expect(Math.min(...waits)).toBeGreaterThanOrEqual(60_000)
  expect(new Set(waits).size).toBeGreaterThan(1)
  expect(load).not.toHaveBeenCalled()
  end()
})
