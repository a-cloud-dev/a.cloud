import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { ANSWER_MS, awaitAnswer, SLOW_MS } from './surfaceAnswer.ts'

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

function waiting(status: number) {
  const asked = vi.fn(async () => status)
  const signedOut = vi.fn()
  const gone = vi.fn()
  const fail = vi.fn()
  const answered = awaitAnswer(asked, { signedOut, gone, fail })
  return { asked, signedOut, gone, fail, answered, told: () => [signedOut, gone, fail].map((one) => one.mock.calls.length) }
}

test('a surface that answers is never asked about', async () => {
  const { asked, answered } = waiting(401)
  answered()
  await vi.advanceTimersByTimeAsync(ANSWER_MS + SLOW_MS)

  expect(asked).not.toHaveBeenCalled()
})

test('a frame without an answer is told apart by what its document says', async () => {
  const guest = waiting(401)
  const older = waiting(404)
  const offline = waiting(0)
  await vi.advanceTimersByTimeAsync(ANSWER_MS)

  expect([guest, older, offline].map(({ told }) => told())).toEqual([[1, 0, 0], [0, 1, 0], [0, 0, 1]])
})

test('a slow surface gets its time, a silent one ends', async () => {
  const slow = waiting(200)
  const silent = waiting(200)
  await vi.advanceTimersByTimeAsync(ANSWER_MS + SLOW_MS - 1)
  slow.answered()
  expect(silent.fail).not.toHaveBeenCalled()
  await vi.advanceTimersByTimeAsync(1)

  expect(silent.fail).toHaveBeenCalledOnce()
  expect(slow.fail).not.toHaveBeenCalled()
})

test('an answer that comes while the document is asked for still counts', async () => {
  let tell: (status: number) => void = () => undefined
  const signedOut = vi.fn()
  const answered = awaitAnswer(() => new Promise((resolve) => (tell = resolve)), { signedOut, gone: vi.fn(), fail: vi.fn() })
  await vi.advanceTimersByTimeAsync(ANSWER_MS)
  answered()
  tell(401)
  await vi.advanceTimersByTimeAsync(0)

  expect(signedOut).not.toHaveBeenCalled()
})
