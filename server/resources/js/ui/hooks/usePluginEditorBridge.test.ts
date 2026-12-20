import { describe, expect, it } from 'vitest'
import { parseEditorMessage } from './usePluginEditorBridge'

const bytes = new Uint8Array([5, 6]).buffer

describe('Editor save acknowledgement messages', () => {
  it('keeps the managed save request ID attached to bytes', () => {
    expect(parseEditorMessage({ type: 'acloud:save-bytes', bytes, requestId: 'save-42' }))
      .toEqual({ type: 'acloud:save-bytes', bytes, requestId: 'save-42' })
  })

  it('continues to accept the original unmanaged save message', () => {
    expect(parseEditorMessage({ type: 'acloud:save-bytes', bytes }))
      .toEqual({ type: 'acloud:save-bytes', bytes })
  })

  it.each([null, '', 0, 'too much', 'a'.repeat(101)])('rejects invalid IDs (%j)', (requestId) => {
    expect(parseEditorMessage({ type: 'acloud:save-bytes', bytes, requestId })).toBeNull()
  })

  it('does not mistake an export or arbitrary payload for a document save', () => {
    expect(parseEditorMessage({ type: 'acloud:export-pdf', bytes, requestId: 'save-42' }))
      .toEqual({ type: 'acloud:export-pdf', bytes })
    expect(parseEditorMessage({ type: 'acloud:save-bytes', bytes: 'invalid' })).toBeNull()
  })
})
