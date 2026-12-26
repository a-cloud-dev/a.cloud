import { describe, expect, test } from 'vitest'
import { folderOf, gigabytesFromBytes } from './teamFolderQuota'

describe('team folder quota', () => {
  test('an empty or invalid field means no limit', () => {
    expect(folderOf({ name: 'Design', quota: '' }).quotaBytes).toBeNull()
    expect(folderOf({ name: 'Design', quota: 'abc' }).quotaBytes).toBeNull()
    expect(folderOf({ name: 'Design', quota: '-1' }).quotaBytes).toBeNull()
  })

  test('gigabytes convert to bytes and back', () => {
    expect(folderOf({ name: 'Design', quota: '2' }).quotaBytes).toBe(2 * 1000 ** 3)
    expect(gigabytesFromBytes(1.5 * 1000 ** 3)).toBe('1.5')
    expect(gigabytesFromBytes(null)).toBe('')
  })
})
