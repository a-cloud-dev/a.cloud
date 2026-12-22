import { describe, expect, test } from 'vitest'
import { isEmptyRoom, isOpeningOtherRoom, roomOfPath, streamLabelKey } from './visit'

describe('pending visits', () => {
  test('the room id is read from a chat path and non-room paths give none', () => {
    expect(roomOfPath('/chat/!abc%3Adef')).toBe('!abc:def')
    expect(roomOfPath('/chat/rooms')).toBeNull()
    expect(roomOfPath('/files/1')).toBeNull()
  })

  test('only a visit to another room shows the loading state', () => {
    expect(isOpeningOtherRoom('/chat/!b', '!a')).toBe(true)
    expect(isOpeningOtherRoom('/chat/!a', '!a')).toBe(false)
    expect(isOpeningOtherRoom(null, '!a')).toBe(false)
    expect(isOpeningOtherRoom('/chat', '!a')).toBe(true)
  })

  test('a room with only membership events is empty and the stream label shows only while closed', () => {
    expect(isEmptyRoom([{ kind: 'state' }, { kind: 'state' }])).toBe(true)
    expect(isEmptyRoom([{ kind: 'state' }, { kind: 'text' }])).toBe(false)
    expect(streamLabelKey(true)).toBeNull()
    expect(streamLabelKey(false)).toBe('chat.reconnecting')
  })
})
