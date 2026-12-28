import { describe, expect, test } from 'vitest'
import { noUserDialog, quotaOf, reduceUserDialog } from './adminDialogState'

test('an empty storage field means no limit, everything else is the bytes it holds', () => {
  expect(quotaOf('5000000000')).toBe(5_000_000_000)
  expect(quotaOf('')).toBeNull()
  expect(quotaOf(undefined)).toBeNull()
})

describe('reduceUserDialog', () => {
  test('opens and closes', () => {
    const create = reduceUserDialog(noUserDialog, { type: 'open', dialog: { kind: 'create' } })
    expect(create.kind).toBe('create')
    expect(reduceUserDialog(create, { type: 'close', dialog: create })).toBe(noUserDialog)
    expect(reduceUserDialog(noUserDialog, { type: 'close', dialog: create })).toBe(noUserDialog)
  })
})
