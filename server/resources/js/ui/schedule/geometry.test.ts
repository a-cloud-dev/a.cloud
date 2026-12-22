import { describe, expect, test } from 'vitest'
import { gutterColumns } from './geometry'

describe('gutterColumns', () => {
  test('one hour column normally', () => {
    expect(gutterColumns(false)).toEqual({ gridTemplateColumns: '3.5rem 1fr' })
  })

  test('two fixed hour columns when a second time zone is shown', () => {
    expect(gutterColumns(true)).toEqual({ gridTemplateColumns: '7rem 1fr' })
  })
})
