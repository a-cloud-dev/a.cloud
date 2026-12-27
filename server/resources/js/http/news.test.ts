import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { CAUGHT_UP, followNews, NEW_EDITION } from './news'

class Stream {
  static opened: Stream[] = []
  onerror = () => {}
  private readonly heard = new Map<string, (event: { data: string }) => void>()
  constructor() {
    Stream.opened.push(this)
  }
  addEventListener(name: string, run: (event: { data: string }) => void) {
    this.heard.set(name, run)
  }
  say(name: string, data = '1') {
    this.heard.get(name)?.({ data })
  }
  close() {}
}

const stops: (() => void)[] = []

beforeEach(() => {
  Stream.opened = []
  vi.stubGlobal('EventSource', Stream)
  vi.stubGlobal('document', { visibilityState: 'visible', addEventListener: () => {}, removeEventListener: () => {} })
  vi.stubGlobal('navigator', { locks: { request: (_name: string, _options: unknown, hold: () => Promise<void>) => hold() } })
})

afterEach(() => {
  stops.splice(0).forEach((stop) => stop())
  vi.unstubAllGlobals()
})

function follow() {
  const heard = vi.fn()
  const live = vi.fn()
  const retries: (() => void)[] = []
  stops.push(followNews(heard, { live, alsoWhenHidden: () => false, later: (run) => (retries.push(run), () => {}) }))
  return { heard, live, retries }
}

test('the first hello of a page loads nothing, the hello after a gap does', () => {
  const { heard, retries } = follow()
  Stream.opened[0]?.say('hello')
  expect(heard).not.toHaveBeenCalled()

  Stream.opened[0]?.onerror()
  retries[0]?.()
  Stream.opened[1]?.say('hello')

  expect(heard.mock.calls).toEqual([[CAUGHT_UP]])
})

test('whether the stream stands is told, so that nothing has to ask while it does', () => {
  const { live, retries } = follow()
  Stream.opened[0]?.say('hello')
  Stream.opened[0]?.onerror()
  retries[0]?.()
  Stream.opened[1]?.say('hello')

  expect(live.mock.calls.map(([isUp]) => isUp)).toEqual([true, false, true])
})

test('a window that only listens learns from the one that leads whether the stream stands', async () => {
  const leading = follow()
  Stream.opened[0]?.say('hello')
  vi.stubGlobal('navigator', { locks: { request: () => new Promise(() => {}) } })
  const listening = follow()

  await vi.waitFor(() => expect(listening.live).toHaveBeenLastCalledWith(true))
  Stream.opened[0]?.say('news')

  await vi.waitFor(() => expect(listening.heard).toHaveBeenCalledWith(null))
  expect(leading.heard).toHaveBeenCalledOnce()
})

test('a new edition names its app', () => {
  const { heard } = follow()
  Stream.opened[0]?.say('hello')
  Stream.opened[0]?.say('edition', 'notes')

  expect(heard.mock.calls).toEqual([[`${NEW_EDITION}notes`]])
})
