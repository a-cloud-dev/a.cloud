import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { follow } from './changes'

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
    this.onmessage?.({ data: JSON.stringify({ only }) })
  }
}

beforeEach(() => {
  FakeSource.opened = []
  pending = []
  vi.stubGlobal('EventSource', FakeSource)
})
afterEach(() => {
  vi.unstubAllGlobals()
})

test('changes that arrive while a reload runs become one further reload', async () => {
  const finish: (() => void)[] = []
  const reload = vi.fn((_: readonly string[] | null) => new Promise<void>((resolve) => finish.push(resolve)))
  follow(() => '/watch/1', reload, later)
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
  const leave = follow(() => '/watch/1', reload, later)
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
  follow(() => url, reload, later)
  const [source] = FakeSource.opened
  if (source) source.readyState = FakeSource.CLOSED

  source?.onerror?.()
  pending[0]?.()

  expect(reload).toHaveBeenCalledWith(null)
  await vi.waitFor(() => expect(FakeSource.opened.at(-1)?.url).toBe('/watch/new'))
})
