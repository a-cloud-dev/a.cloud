import { describe, expect, test } from 'vitest'
import { navigableHref } from './links'

describe('rich text link clicks', () => {
  test('follow internal and web links when navigation is wanted', () => {
    expect(navigableHref('/wiki/pages/3', true)).toBe('/wiki/pages/3')
    expect(navigableHref('https://example.com/a', true)).toBe('https://example.com/a')
    expect(navigableHref('/wiki/pages/3', false)).toBeNull()
  })

  test('never follow script, data or protocol relative targets', () => {
    for (const href of ['javascript:alert(1)', 'data:text/html,x', 'vbscript:x', '//evil.example/x', '', null, undefined]) {
      expect(navigableHref(href, true)).toBeNull()
    }
  })
})
