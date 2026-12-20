import { describe, expect, it } from 'vitest'
import { canAuthorDesignTextAndFrames } from './designEngine'

const current = { pluginId: 'design', id: 'design', mode: 'engine', capabilities: ['acloud-design-engine-v1', 'acloud-design-authoring-v1'] } satisfies NonNullable<Parameters<typeof canAuthorDesignTextAndFrames>[0]>

describe('Design authoring tools', () => {
  it('requires an explicitly equipped native Design or Figma import contribution', () => {
    expect(canAuthorDesignTextAndFrames(current)).toBe(true)
    expect(canAuthorDesignTextAndFrames({ ...current, id: 'figma-import' })).toBe(true)
    expect(canAuthorDesignTextAndFrames({ ...current, mode: 'canvas' })).toBe(false)
    expect(canAuthorDesignTextAndFrames({ ...current, id: 'other' })).toBe(false)
    expect(canAuthorDesignTextAndFrames({ ...current, capabilities: ['acloud-design-engine-v1'] })).toBe(false)
  })

  it('does not advertise commands in a live contribution before live authoring is mapped', () => {
    for (const live of ['acloud-design-live-v2', 'acloud-design-native-live-v1']) {
      expect(canAuthorDesignTextAndFrames({ ...current, capabilities: [...current.capabilities, live] })).toBe(false)
    }
  })
})
