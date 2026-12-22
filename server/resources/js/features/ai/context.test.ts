import { describe, expect, test } from 'vitest'
import { detectAiContext } from './context'

describe('detectAiContext', () => {
  test('extracts the file a plugin page has open', () => {
    const ctx = detectAiContext('/apps/slides/9003', {
      view: { file: { id: 9003, name: 'Pitch Deck 2027.pptx' }, editor: { pluginId: 'slides' } },
    })
    expect(ctx).toEqual({
      app: 'home',
      path: '/apps/slides/9003',
      title: 'Pitch Deck 2027.pptx',
      fileId: 9003,
      fileKind: 'slides',
      roomId: null,
      threadId: null,
      pageId: null,
    })
  })

  test('falls back to home outside files', () => {
    expect(detectAiContext('/account', {}).app).toBe('home')
    expect(detectAiContext('/files/folders/4', {}).app).toBe('files')
  })
})
