import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { Overlays } from './Overlays'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

type Reload = { only: string[]; onSuccess?: () => void }

const { reload, page } = vi.hoisted(() => {
  const props: { me: { id: number }; badges?: Record<string, number> } = { me: { id: 7 } }
  return { reload: vi.fn((options: Reload) => options.onSuccess?.()), page: { props, url: '/files' } }
})

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  usePage: () => page,
  usePoll: () => undefined,
  router: { reload, visit: () => undefined, on: () => () => undefined },
}))

class Stream extends EventTarget {
  static latest: Stream | undefined
  onerror = null
  constructor() {
    super()
    Stream.latest = this
  }
  close() {}
}

let root: Root
let clock = Date.now()

const hello = () => act(async () => void Stream.latest?.dispatchEvent(new MessageEvent('hello', { data: '1' })))
const wait = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))
const turn = (visibility: DocumentVisibilityState) =>
  act(async () => {
    Object.defineProperty(document, 'visibilityState', { configurable: true, value: visibility })
    document.dispatchEvent(new Event('visibilitychange'))
  })
const asked = () => reload.mock.calls.map(([options]) => options.only.join('+'))
const forNumbers = () => asked().filter((only) => only.includes('badges'))

beforeEach(async () => {
  clock += 600_000
  vi.useFakeTimers({ now: clock })
  vi.stubGlobal('EventSource', Stream)
  Object.defineProperty(navigator, 'locks', {
    configurable: true,
    value: { request: (_name: string, _options: object, hold: () => Promise<void>) => hold() },
  })
  delete page.props.badges
  root = createRoot(document.createElement('div'))
  await act(async () => root.render(<Overlays />))
  page.props.badges = { chat: 1 }
  await act(async () => root.render(<Overlays />))
  await hello()
  await wait(31_000)
  reload.mockClear()
})

afterEach(async () => {
  await turn('visible')
  await act(async () => root.unmount())
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

test('after the stream reconnected a page asks for its numbers with its news, once in 30 seconds', async () => {
  await hello()
  await hello()
  const soon = asked()
  await wait(31_000)
  await hello()

  expect(soon).toEqual(['notifications+badges', 'notifications'])
  expect(forNumbers()).toHaveLength(2)
})

test('a tab that is shown again asks for its numbers once, not at every change of tabs', async () => {
  await turn('hidden')
  await turn('visible')
  await hello()
  await turn('hidden')
  await turn('visible')

  expect(forNumbers()).toEqual(['notifications+badges'])
})

test('a page without an app that counts asks only for its news', async () => {
  page.props.badges = {}
  await act(async () => root.render(<Overlays />))
  await turn('hidden')
  await turn('visible')
  await hello()

  expect(asked()).not.toHaveLength(0)
  expect(forNumbers()).toEqual([])
})
