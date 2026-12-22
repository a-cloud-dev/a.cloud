import { describe, expect, test } from 'vitest'
import { pluginUrl } from './path.ts'

const origin = 'https://cloud.example'
const resolve = (path: string) => pluginUrl('notes', path, origin)

describe('visits of a plugin stay below its own path', () => {
  test.each([
    ['/', '/apps/notes'],
    ['/7', '/apps/notes/7'],
    ['/boards/7?filter=a%2Fb&x=..', '/apps/notes/boards/7?filter=a%2Fb&x=..'],
    ['/a/../b', '/apps/notes/b'],
  ])('%s is allowed', (path, expected) => {
    expect(resolve(path)).toBe(expected)
  })

  test.each([
    '',
    'settings',
    '//evil.example/x',
    'https://evil.example/',
    'javascript:alert(1)',
    '/..',
    '/../settings',
    '/../../settings',
    '/../notes-admin',
    '/a/../../files',
    '/%2e%2e/settings',
    '/%2E%2E%2Fsettings',
    '/..%2fsettings',
    '/..%5csettings',
    '/%252e%252e/settings',
    '/a%00',
    '/\\evil.example',
    '/..\\settings',
    '/a\nb',
    '/.\t./settings',
    '/ ../settings',
  ])('%j is refused', (path) => {
    expect(resolve(path)).toBeNull()
  })

  test('a plugin id that is not a plain name is refused', () => {
    expect(pluginUrl('../settings', '/', origin)).toBeNull()
    expect(pluginUrl('a/b', '/', origin)).toBeNull()
  })
})
