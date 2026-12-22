import { describe, expect, test } from 'vitest'
import { activeHref } from './activeHref'

const hrefs = ['/apps/sample', '/apps/sample/board']

describe('activeHref', () => {
  test('marks the longest entry that covers the path', () => {
    expect(activeHref(hrefs, '/apps/sample/board')).toBe('/apps/sample/board')
    expect(activeHref(hrefs, '/apps/sample/board/7')).toBe('/apps/sample/board')
    expect(activeHref(hrefs, '/apps/sample/7')).toBe('/apps/sample')
  })

  test('marks nothing outside the entries and never matches half a segment', () => {
    expect(activeHref(hrefs, '/apps/sampler')).toBeUndefined()
    expect(activeHref(['/apps/sample/board'], '/apps/sample/boards')).toBeUndefined()
  })
})
