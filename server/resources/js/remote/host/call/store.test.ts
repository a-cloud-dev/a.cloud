import { afterEach, describe, expect, test } from 'vitest'
import { closeCall, isCallRunning, openCall, report, type CallEvent } from './store'

const request = { plugin: 'talk', room: '!a', title: 'A', to: null }

afterEach(() => closeCall())

describe('the call of the shell', () => {
  test('a page that comes back hears the call it left running, and the call goes on without it', () => {
    const first: CallEvent[] = []
    const detach = openCall(request, (event) => first.push(event))
    report({ name: 'joined' })
    report({ name: 'people', names: ['Ada'] })
    detach()
    expect(isCallRunning()).toBe(true)
    report({ name: 'people', names: ['Ada', 'Bob'] })
    expect(first).toHaveLength(2)
    const again: CallEvent[] = []
    openCall(request, (event) => again.push(event))
    expect(again).toEqual([{ name: 'joined' }, { name: 'people', names: ['Ada', 'Bob'] }])
  })

  test('another call cannot take over a joined one', () => {
    openCall(request, () => undefined)
    report({ name: 'joined' })
    const other: CallEvent[] = []
    openCall({ ...request, room: '!b' }, (event) => other.push(event))
    expect(other).toEqual([{ name: 'ended' }])
  })
})
