import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { later } from '@/ui/timers'
import { followNews } from './news'

class Stream extends EventTarget {
  static open: Stream[] = []
  onerror = null
  constructor() {
    super()
    Stream.open.push(this)
  }
  close() {}
  say(name: string) {
    this.dispatchEvent(new MessageEvent(name, { data: '1' }))
  }
}

const follow = () => {
  const heard = vi.fn()
  const stop = followNews(heard, { later, alsoWhenHidden: () => false, live: () => undefined })
  const numbers = () => heard.mock.calls.filter(([app]) => app === '*').length
  const [stream] = Stream.open
  if (!stream) throw new Error('no stream was opened')
  return { numbers, stop, stream }
}

beforeEach(() => {
  vi.useFakeTimers()
  vi.stubGlobal('EventSource', Stream)
  Object.defineProperty(navigator, 'locks', {
    configurable: true,
    value: { request: (_name: string, _options: object, hold: () => Promise<void>) => hold() },
  })
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  Stream.open = []
})

test('after a gap a page asks for its numbers once, a moment later', async () => {
  const { numbers, stop, stream } = follow()

  stream.say('numbers')
  stream.say('numbers')
  await vi.advanceTimersByTimeAsync(999)
  const early = numbers()
  await vi.advanceTimersByTimeAsync(4001)

  expect([early, numbers()]).toEqual([0, 1])
  stop()
})

test('pages ask at different moments', async () => {
  const chance = vi.spyOn(Math, 'random').mockReturnValueOnce(0).mockReturnValueOnce(0.99)
  const { numbers, stop, stream } = follow()

  stream.say('numbers')
  await vi.advanceTimersByTimeAsync(1000)
  const first = numbers()
  stream.say('numbers')
  await vi.advanceTimersByTimeAsync(1000)
  const second = numbers()
  await vi.advanceTimersByTimeAsync(4000)

  expect([first, second, numbers()]).toEqual([1, 1, 2])
  chance.mockRestore()
  stop()
})

test('a page that was left asks for nothing', async () => {
  const { numbers, stop, stream } = follow()

  stream.say('numbers')
  stop()
  await vi.advanceTimersByTimeAsync(5000)

  expect(numbers()).toBe(0)
})
