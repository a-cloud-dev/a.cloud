import { expect, test } from 'vitest'
import { pluginColors } from './usePluginTheme'

test('canvas and editor themes follow shell colors without clearing missing defaults', () => {
  const values: Record<string, string> = { '--primary': ' #5e6ad2 ', '--color-primary': 'red', '--subtle-foreground': '#888', '--color-card': '#fff' }
  expect(pluginColors({ getPropertyValue: key => values[key] ?? '' })).toEqual({
    '--color-primary': '#5e6ad2',
    '--color-subtle': '#888',
    '--color-card': '#fff',
  })
})
