import { describe, expect, test } from 'vitest'
import { detectAiContext } from './context'

describe('detectAiContext', () => {
  test('extracts open Office presentation file metadata', () => {
    const ctx = detectAiContext('/office/9003', {
      editor: { kind: 'presentation', file: { id: 9003, name: 'Pitch Deck 2027.pptx' } },
    })
    expect(ctx).toEqual({
      app: 'office',
      path: '/office/9003',
      title: 'Pitch Deck 2027.pptx',
      fileId: 9003,
      fileKind: 'presentation',
      roomId: null,
      threadId: null,
      pageId: null,
    })
  })

  test('falls back to home outside files and documents', () => {
    expect(detectAiContext('/account', {}).app).toBe('home')
    expect(detectAiContext('/files/folders/4', {}).app).toBe('files')
  })
})
