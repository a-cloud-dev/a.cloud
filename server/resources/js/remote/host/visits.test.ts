import { describe, expect, test } from 'vitest'
import type { Errors } from '@a-cloud/ui/protocol'
import { createVisits, type Visit } from './visits.ts'

const visit = (id: number, method: Visit['method'], background = false): Visit => ({ t: 'visit', i: 1, path: '/', data: {}, only: [], files: [], id, method, background })

function harness() {
  const started: number[] = []
  const answers: [number, Errors][] = []
  const failures: string[] = []
  const running = new Map<number, (errors: Errors) => void>()
  let time = 0
  const timers: { at: number; run: () => void }[] = []
  const visits = createVisits({
    start: (message) => {
      started.push(message.id)
      return new Promise<Errors>((resolve) => running.set(message.id, resolve))
    },
    answer: (message, errors) => answers.push([message.id, errors]),
    visiting: () => {},
    fail: (reason) => failures.push(reason),
    now: () => time,
    later: (run, ms) => {
      const timer = { at: time + ms, run }
      timers.push(timer)
      return () => void timers.splice(timers.indexOf(timer) >>> 0, 1)
    },
  })
  const finish = async (id: number, errors: Errors = {}) => {
    running.get(id)?.(errors)
    await Promise.resolve()
  }
  const pass = (ms: number) => {
    time += ms
    for (const timer of timers.filter((timer) => timer.at <= time)) {
      timers.splice(timers.indexOf(timer), 1)
      timer.run()
    }
  }
  return { visits, started, answers, failures, finish, pass }
}

describe('the line of the visits of a page', () => {
  test('changes wait for each other and each runs once, in order', async () => {
    const { visits, started, answers, finish } = harness()

    visits.add(visit(1, 'post'))
    visits.add(visit(2, 'post'))
    visits.add(visit(3, 'delete'))
    expect(started).toEqual([1])

    await finish(1, { title: 'taken' })
    await finish(2)
    await finish(3)

    expect(started).toEqual([1, 2, 3])
    expect(answers).toEqual([
      [1, { title: 'taken' }],
      [2, {}],
      [3, {}],
    ])
  })

  test('the last press to read a page wins at once and the answer before is thrown away', async () => {
    const { visits, started, answers, finish } = harness()

    visits.add(visit(1, 'get'))
    visits.add(visit(2, 'get'))
    visits.add(visit(3, 'get'))

    expect(started).toEqual([1, 2, 3])
    expect(answers).toEqual([
      [1, {}],
      [2, {}],
    ])
    await finish(1, { late: 'answer' })
    await finish(3)
    expect(answers).toEqual([
      [1, {}],
      [2, {}],
      [3, {}],
    ])
  })

  test('a read waits for a change that runs, and only the latest read is kept', async () => {
    const { visits, started, answers, finish } = harness()

    visits.add(visit(1, 'post'))
    visits.add(visit(2, 'get'))
    visits.add(visit(3, 'get'))
    expect(started).toEqual([1])
    expect(answers).toEqual([[2, {}]])

    await finish(1)

    expect(started).toEqual([1, 3])
  })

  test('quick ticking is held back and not ended', async () => {
    const { visits, started, failures, finish, pass } = harness()

    for (let id = 1; id <= 45; id += 1) {
      visits.acted()
      visits.add(visit(id, 'post'))
      await finish(id)
    }
    expect(started).toHaveLength(20)
    expect(failures).toEqual([])

    for (let round = 0; round < 3; round += 1) {
      pass(10_000)
      for (const id of [...started]) await finish(id)
      for (let id = 21; id <= 45; id += 1) await finish(id)
    }

    expect(started).toEqual(Array.from({ length: 45 }, (_, index) => index + 1))
    expect(failures).toEqual([])
  })

  test('a page that floods without a person is ended', () => {
    const { visits, failures } = harness()

    for (let id = 1; id <= 90; id += 1) visits.add(visit(id, 'post'))

    expect(failures).toEqual(['too many visits'])
  })

  test('a visit in the background runs beside the line and counts to the rate', () => {
    const { visits, started } = harness()

    visits.add(visit(1, 'post'))
    visits.add(visit(2, 'get', true))

    expect(started).toEqual([1, 2])
  })
})
