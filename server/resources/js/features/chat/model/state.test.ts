import { describe, expect, test } from 'vitest'
import { NEW_CHAT, newChatReady, newChatReducer } from './newChat'
import { ROOM_START, roomReducer } from './roomState'

describe('chat state', () => {
  test('a direct chat needs exactly one person, a room needs a name', () => {
    expect(newChatReady(NEW_CHAT)).toBe(false)
    const one = newChatReducer(NEW_CHAT, { type: 'toggle', username: 'anna' })
    expect(newChatReady(one)).toBe(true)
    const room = newChatReducer(one, { type: 'kind', direct: false })
    expect(newChatReady(room)).toBe(false)
    expect(newChatReady(newChatReducer(room, { type: 'name', name: 'Design' }))).toBe(true)
  })

  test('encryption stays selected when switching between a direct chat and a room', () => {
    const encrypted = newChatReducer(NEW_CHAT, { type: 'encryption', encrypted: true })
    expect(newChatReducer(encrypted, { type: 'kind', direct: false }).encrypted).toBe(true)
    expect(newChatReducer(encrypted, { type: 'reset' }).encrypted).toBe(false)
  })

  test('closing the new chat dialog clears its draft and selection', () => {
    const draft = newChatReducer(NEW_CHAT, { type: 'toggle', username: 'anna' })
    expect(newChatReducer(draft, { type: 'reset' })).toEqual(NEW_CHAT)
  })

  test('switching a room panel toggles between details and closed', () => {
    expect(roomReducer(ROOM_START, { type: 'panel' }).panel).toBe('closed')
  })
})
