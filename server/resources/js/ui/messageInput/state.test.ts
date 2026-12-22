import { describe, expect, test } from 'vitest'
import { inputReducer, inputWith } from './state'

describe('message input state', () => {
  test('typing resets the suggestion cursor and reopens a dismissed list', () => {
    const closed = inputReducer({ ...inputWith('Hi @a'), active: 2 }, { type: 'dismiss' })
    expect(closed.dismissed).toBe(true)
    expect(inputReducer(closed, { type: 'edit', text: 'Hi @an', caret: 6 })).toMatchObject({ active: 0, dismissed: false, text: 'Hi @an' })
  })

  test('after sending the text is gone, but not what was typed in the meantime', () => {
    const sending = inputReducer(inputWith('hello'), { type: 'send' })
    expect(inputReducer(sending, { type: 'sent', text: 'hello' })).toMatchObject({ text: '', busy: false })
    const more = inputReducer(sending, { type: 'edit', text: 'hello and more', caret: 14 })
    expect(inputReducer(more, { type: 'sent', text: 'hello' }).text).toBe(' and more')
  })

  test('a failed send keeps the text and marks the draft until you type again', () => {
    const failed = inputReducer(inputReducer(inputWith('hello'), { type: 'send' }), { type: 'failed' })
    expect(failed).toMatchObject({ text: 'hello', failed: true, busy: false })
    expect(inputReducer(failed, { type: 'edit', text: 'hello!', caret: 6 }).failed).toBe(false)
  })

  test('a new start text replaces the draft', () => {
    expect(inputReducer(inputWith('old'), { type: 'load', text: 'new' })).toMatchObject({ source: 'new', text: 'new', caret: 3 })
  })
})
