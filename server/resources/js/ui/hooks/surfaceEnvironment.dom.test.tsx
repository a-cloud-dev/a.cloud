import { afterEach, expect, test, vi } from 'vitest'
import { surfaceTheme } from './surfaceEnvironment'

afterEach(() => vi.unstubAllGlobals())

test('a surface is dark when the system is and the person chose nothing', () => {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('dark'), addEventListener: () => undefined }))
  document.documentElement.dataset.theme = 'dark'
  expect(surfaceTheme().dark).toBe(true)
})
