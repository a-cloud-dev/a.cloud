import { describe, expect, test } from 'vitest'
import { CALL_START, callReducer, startsGroup, type CallMessage } from './callState'

const message = (id: number): CallMessage => ({ id: String(id), name: 'Ada', text: `line ${id}`, at: id, mine: false })

describe('call state', () => {
  test('messages count as unread until the chat is opened', () => {
    const waiting = [1, 2, 3].reduce((state, id) => callReducer(state, { type: 'message', message: message(id) }), CALL_START)
    expect(waiting.unread).toBe(3)
    const open = callReducer(waiting, { type: 'chat', open: true })
    expect(open.unread).toBe(0)
    expect(callReducer(open, { type: 'message', message: message(4) }).unread).toBe(0)
  })

  test('the newest 500 messages are kept and later ones still count as unread', () => {
    const full = Array.from({ length: 501 }, (_, id) => id).reduce((state, id) => callReducer(state, { type: 'message', message: message(id) }), CALL_START)
    expect(full.messages).toHaveLength(500)
    expect(full.messages[0]?.id).toBe('1')
    const seen = callReducer(callReducer(full, { type: 'chat', open: true }), { type: 'chat', open: false })
    expect(callReducer(seen, { type: 'message', message: message(501) }).unread).toBe(1)
  })

  test('the layout switches between grid and speaker and keeps the open chat', () => {
    const chat = callReducer(CALL_START, { type: 'chat', open: true })
    expect(callReducer(chat, { type: 'layout' })).toMatchObject({ chatOpen: true, layout: 'speaker' })
    expect(callReducer(callReducer(chat, { type: 'layout' }), { type: 'layout' }).layout).toBe('grid')
  })

  test('messages of one person within five minutes form a group', () => {
    const first = message(1)
    expect(startsGroup(undefined, first)).toBe(true)
    expect(startsGroup(first, { ...first, at: 60_000 })).toBe(false)
    expect(startsGroup(first, { ...first, at: 400_000 })).toBe(true)
    expect(startsGroup(first, { ...first, name: 'Bea' })).toBe(true)
    expect(startsGroup(first, { ...first, mine: true })).toBe(true)
  })
})
