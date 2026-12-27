import { expect, test } from 'vitest'
import type { HostMessage } from '@a-cloud/ui/protocol'
import { createChanges } from './changes.ts'

const event = (seq: number, name: string, detail: string | null, node = 2): HostMessage => ({ t: 'event', i: 1, seq, node, name, detail })

function start() {
  const sent: HostMessage[] = []
  let due: (() => void) | null = null
  const changes = createChanges(
    (message) => sent.push(message),
    (run) => {
      due = run
      return () => {
        due = null
      }
    },
  )
  const frame = () => {
    const run = due
    due = null
    run?.()
  }
  return { changes, frame, said: () => sent.map((message) => (message.t === 'event' ? `${message.name}:${message.detail}` : message.t)) }
}

test('three hundred letters are two messages, the first and the newest', () => {
  const { changes, frame, said } = start()
  for (let at = 1; at <= 300; at += 1) changes.say(event(at, 'change', 'x'.repeat(at)))
  expect(said()).toEqual(['change:x'])
  frame()
  frame()
  expect(said()).toEqual(['change:x', `change:${'x'.repeat(300)}`])
})

test('the last letter goes before a press, and before a letter of another field', () => {
  const { changes, said } = start()
  changes.say(event(1, 'change', 'a'))
  changes.say(event(2, 'change', 'ab'))
  changes.say(event(3, 'press', null, 3))
  changes.say(event(4, 'change', 'abc'))
  changes.say(event(5, 'change', 'z', 4))
  changes.say(event(6, 'commit', 'z', 4))
  expect(said()).toEqual(['change:a', 'change:ab', 'press:null', 'change:abc', 'change:z', 'commit:z'])
})

test('a page that is gone hears nothing more', () => {
  const { changes, frame, said } = start()
  changes.say(event(1, 'change', 'a'))
  changes.say(event(2, 'change', 'ab'))
  changes.drop()
  frame()
  expect(said()).toEqual(['change:a'])
})
