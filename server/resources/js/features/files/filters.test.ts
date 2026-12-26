import { describe, expect, test } from 'vitest'
import { entryOf } from '@/test-utils'
import { applyFilters, noFilters, ownersOf } from './filters'

const NOW = 1_700_100_000

describe('applyFilters', () => {
  const folder = entryOf({ id: 1, name: 'Projekte', isDir: true, mime: 'inode/directory', modifiedAt: NOW - 100 })
  const sheet = entryOf({ id: 2, name: 'Budget.xlsx', mime: 'application/vnd.ms-excel', modifiedAt: NOW - 3 * 86_400 })
  const old = entryOf({ id: 3, name: 'Alt.pdf', mime: 'application/pdf', modifiedAt: NOW - 90 * 86_400, owner: { id: 7, username: 'ben', displayName: 'Ben Keller' } })
  const all = [folder, sheet, old]

  test('no filter keeps everything', () => {
    expect(applyFilters(all, noFilters, NOW)).toHaveLength(3)
  })

  test('kind keeps only that type', () => {
    expect(applyFilters(all, { ...noFilters, kind: 'folder' }, NOW).map((entry) => entry.id)).toEqual([1])
    expect(applyFilters(all, { ...noFilters, kind: 'sheet' }, NOW).map((entry) => entry.id)).toEqual([2])
  })

  test('owner keeps that person', () => {
    expect(applyFilters(all, { ...noFilters, owner: 7 }, NOW).map((entry) => entry.id)).toEqual([3])
  })

  test('modified keeps what changed inside the window', () => {
    expect(applyFilters(all, { ...noFilters, modified: 'week' }, NOW).map((entry) => entry.id)).toEqual([1, 2])
    expect(applyFilters(all, { ...noFilters, modified: 'today' }, NOW).map((entry) => entry.id)).toEqual([1])
  })

  test('name finds a part of it, whatever its case', () => {
    expect(applyFilters(all, { ...noFilters, name: 'BUDG' }, NOW).map((entry) => entry.id)).toEqual([2])
    expect(applyFilters(all, { ...noFilters, name: 'nothing' }, NOW)).toEqual([])
  })

  test('filters combine', () => {
    expect(applyFilters(all, { kind: 'sheet', owner: 1, modified: 'month', place: null, name: 'budget' }, NOW).map((entry) => entry.id)).toEqual([2])
  })

  test('owners are unique and sorted by name', () => {
    expect(ownersOf(all).map((owner) => owner.name)).toEqual(['Anna Weber', 'Ben Keller'])
  })
})
