import { expect, test } from 'vitest'
import { inTurn } from './inTurn.ts'

const settled = () => new Promise((resolve) => setTimeout(resolve, 0))

function stage() {
  const heard: string[] = []
  const ways = new Map<string, Promise<void>>()
  const turn = inTurn<string>((said) => heard.push(said), (said) => ways.get(said))
  const waitFor = (said: string) => {
    const way = { resolve: () => {}, reject: (_cause: Error) => {} }
    ways.set(said, new Promise<void>((resolve, reject) => Object.assign(way, { resolve, reject })))
    return way
  }
  return { heard, turn, waitFor }
}

test('what needs nothing is heard at once', () => {
  const { heard, turn } = stage()
  turn.say('a')
  expect(heard).toEqual(['a'])
})

test('nothing overtakes what waits', async () => {
  const { heard, turn, waitFor } = stage()
  const [first, second] = [waitFor('a'), waitFor('c')]
  for (const said of ['a', 'b', 'c', 'd']) turn.say(said)
  expect(heard).toEqual([])
  first.resolve()
  await settled()
  expect(heard).toEqual(['a', 'b'])
  second.resolve()
  await settled()
  expect(heard).toEqual(['a', 'b', 'c', 'd'])
})

test('what cannot be fetched holds nobody up', async () => {
  const { heard, turn, waitFor } = stage()
  const way = waitFor('a')
  turn.say('a')
  turn.say('b')
  way.reject(new Error('offline'))
  await settled()
  expect(heard).toEqual(['a', 'b'])
})

test('what waits is forgotten with its app', async () => {
  const { heard, turn, waitFor } = stage()
  const way = waitFor('a')
  turn.say('a')
  turn.drop()
  turn.say('new')
  way.resolve()
  await settled()
  expect(heard).toEqual(['new'])
})
