import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { beforeUnload } from './beforeUnload'
import { whenStayed } from './stayed'

const heard = vi.fn<() => void>()
const ends: (() => void)[] = []

beforeEach(() => {
  vi.useFakeTimers()
  ends.push(whenStayed(heard))
})
afterEach(() => {
  ends.splice(0).forEach((end) => end())
  heard.mockClear()
  vi.useRealTimers()
})

const close = () => window.dispatchEvent(new Event('beforeunload', { cancelable: true }))

test('two parts that ask at the same closing tell once that the person stayed', () => {
  ends.push(beforeUnload(() => true), beforeUnload(() => true))
  close()
  vi.advanceTimersByTime(3000)
  expect(heard).toHaveBeenCalledTimes(1)
})

test('nobody is told when nothing asked, or when the page ends', () => {
  close()
  vi.advanceTimersByTime(3000)
  ends.push(beforeUnload(() => true))
  close()
  vi.advanceTimersByTime(200)
  window.dispatchEvent(new Event('pagehide'))
  vi.advanceTimersByTime(3000)
  expect(heard).not.toHaveBeenCalled()
})
