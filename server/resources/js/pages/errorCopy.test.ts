import { describe, expect, test } from 'vitest'
import { errorCopy } from './errorCopy'

describe('errorCopy', () => {
  test('a signed-out visitor of a missing public link is told it expired, without a way into the files', () => {
    expect(errorCopy(404, false, '/s/abc')).toEqual({ title: 'public.gone.title', body: 'public.gone.body', home: false })
  })

  test('signed-in people keep the way back to their files', () => {
    expect(errorCopy(404, true, '/s/abc').home).toBe(true)
    expect(errorCopy(404, true, '/s/abc').title).toBe('error.notFound.title')
  })

  test('a page that needs files says that they are not available yet', () => {
    expect(errorCopy(501, true, '/apps/notes')).toEqual({ title: 'error.unavailable.title', body: 'error.unavailable.files', home: true })
  })

  test('other pages and statuses use the generic copy', () => {
    expect(errorCopy(404, false, '/files/9').title).toBe('error.notFound.title')
    expect(errorCopy(403, true, '/files/9').title).toBe('error.forbidden.title')
    expect(errorCopy(500, false, '/s/abc').title).toBe('error.generic.title')
  })
})
