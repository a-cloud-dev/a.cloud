import { describe, expect, test } from 'vitest'
import { failedVisit } from './failedVisit'

describe('a visit that was refused', () => {
  test('shows the not found page the server answered with', () => {
    expect(failedVisit(404, { 'x-inertia': 'true' })).toBe('page')
  })

  test('leads to the sign-in when it has ended', () => {
    expect(failedVisit(401, { 'x-inertia': 'true' })).toBe('signedOut')
  })

  test('keeps the page and says why when the server sent no page or something else went wrong', () => {
    expect([failedVisit(404, {}), failedVisit(403, { 'x-inertia': 'true' }), failedVisit(500, { 'x-inertia': 'true' })]).toEqual(['failed', 'forbidden', 'failed'])
  })
})
