import { expect, test, vi } from 'vitest'
import { createSettling } from './settling.ts'

const begin = () => {
  const world = { isIdle: true, answered: 0, wait: () => {} }
  const ask = vi.fn(() => 5)
  const settling = createSettling({
    isIdle: () => world.isIdle,
    ask,
    answered: () => world.answered,
    later: (run) => {
      world.wait = run
      return () => {
        world.wait = () => {}
      }
    },
  })
  return { world, ask, settling }
}

test('a page is busy until it has drawn the last answer', () => {
  const { world, settling } = begin()
  expect(settling.isBusy()).toBe(false)
  settling.start()
  expect(settling.isBusy()).toBe(true)
  world.wait()
  expect(settling.isBusy()).toBe(true)
  world.answered = 5
  expect(settling.isBusy()).toBe(false)
})

test('a page that asked again meanwhile is not asked whether it has drawn', () => {
  const { world, ask, settling } = begin()
  settling.start()
  world.isIdle = false
  world.wait()
  expect(ask).not.toHaveBeenCalled()
  expect(settling.isBusy()).toBe(true)
  settling.drop()
  world.isIdle = true
  expect(settling.isBusy()).toBe(false)
})
