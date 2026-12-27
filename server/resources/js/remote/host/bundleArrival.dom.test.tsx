import { afterEach, expect, test, vi } from 'vitest'
import { onBundle } from './bundleArrival.ts'

type Line = { arrive: (names: string[]) => void; isWatched: boolean }
const line: Line = { arrive: () => undefined, isWatched: false }

class Observer {
  constructor(hear: (list: { getEntries: () => { name: string }[] }) => void) {
    line.arrive = (names) => {
      if (line.isWatched) hear({ getEntries: () => names.map((name) => ({ name })) })
    }
  }
  observe(asked: unknown) {
    expect(asked).toEqual({ type: 'resource', buffered: true })
    line.isWatched = true
  }
  disconnect() {
    line.isWatched = false
  }
}

vi.stubGlobal('PerformanceObserver', Observer)
afterEach(() => (line.isWatched = false))

test('it is told once, when the program of the app is there, and not for other files', () => {
  const run = vi.fn()
  onBundle(run)
  line.arrive(['https://cloud.test/build/assets/app-1.js', 'https://cloud.test/apps/notes/uploads'])
  expect(run).not.toHaveBeenCalled()
  line.arrive(['https://cloud.test/build/assets/x.js', 'https://cloud.test/apps/notes/bundle/9ab.js'])
  line.arrive(['https://cloud.test/apps/tasks/bundle/77.js'])
  expect(run).toHaveBeenCalledTimes(1)
})
