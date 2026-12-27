import { describe, expect, test } from 'vitest'
import { errorCopy } from './errorCopy'

describe('errorCopy', () => {
  test('a signed-out visitor of a missing public link is told it expired, without a way into the files', () => {
    expect(errorCopy({ status: 404 }, false, '/s/abc')).toEqual({ title: 'public.gone.title', body: 'public.gone.body', home: false, again: false })
  })

  test('signed-in people keep the way back to their files', () => {
    expect(errorCopy({ status: 404 }, true, '/s/abc')).toMatchObject({ title: 'error.notFound.title', home: true })
  })

  test('a page that needs files says that they are not available yet', () => {
    expect(errorCopy({ status: 501 }, true, '/apps/notes')).toEqual({ title: 'error.unavailable.title', body: 'error.unavailable.files', home: true, again: false })
  })

  test('other pages and statuses use the generic copy', () => {
    expect(errorCopy({ status: 404 }, false, '/files/9').title).toBe('error.notFound.title')
    expect(errorCopy({ status: 403 }, true, '/files/9').title).toBe('error.forbidden.title')
    expect(errorCopy({ status: 500 }, false, '/s/abc').title).toBe('error.generic.title')
  })

  test('a page without room or time says so, and only what may pass offers to try again', () => {
    expect([503, 504].map((status) => errorCopy({ status, busy: true }, true, '/apps/calendar'))).toEqual(Array(2).fill({ title: 'busy', body: 'busy.body', home: true, again: true }))
    expect(errorCopy({ status: 503 }, true, '/apps/calendar').title).toBe('error.generic.title')
    expect([502, 503, 404, 403, 419].map((status) => errorCopy({ status }, true, '/files').again)).toEqual([true, true, false, false, false])
  })
})
