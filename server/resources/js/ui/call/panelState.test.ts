import { expect, test } from 'vitest'
import { PANEL_START, followSide } from './panelState'

test('a side panel of the page replaces the people panel and leaves the settings open', () => {
  expect(followSide({ panel: 'people', hadSide: false }, true)).toEqual({ panel: null, hadSide: true })
  expect(followSide({ panel: 'settings', hadSide: false }, true)).toEqual({ panel: 'settings', hadSide: true })
  expect(followSide({ panel: 'people', hadSide: true }, true).panel).toBe('people')
  expect(followSide(PANEL_START, false)).toBe(PANEL_START)
})
