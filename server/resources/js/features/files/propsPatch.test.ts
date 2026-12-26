import { describe, expect, test } from 'vitest'
import { entryOf } from '@/test-utils'
import { patchEntries, rowsOf } from './propsPatch'
import { reduceDialog, noDialog } from './dialogState'

describe('patchEntries', () => {
  const a = entryOf({ id: 1, name: 'a' })
  const b = entryOf({ id: 2, name: 'b' })
  const folder = entryOf({ id: 10, name: 'Docs', isDir: true })
  const props = { folder, crumbs: [{ id: 10, name: 'Docs' }], entries: { data: [a, b], total: 1200 } }

  test('updates matching entries in a folder view', () => {
    const patch = patchEntries(props, new Set([1]), (entry) => ({ ...entry, isStarred: true }))
    expect(rowsOf(patch.entries)?.map((entry) => entry.isStarred)).toEqual([true, false])
  })

  test('a removed entry shortens the length the folder tells', () => {
    expect(patchEntries(props, new Set([2]), () => null).entries).toEqual({ data: [a], total: 1199 })
  })

  test('removes entries when the update returns null', () => {
    expect(patchEntries({ entries: [a, b] }, new Set([2]), () => null).entries).toEqual([a])
  })

  test('renaming the open folder also renames its crumb', () => {
    const patch = patchEntries(props, new Set([10]), (entry) => ({ ...entry, name: 'Papers' }))
    expect(patch.crumbs?.[0]?.name).toBe('Papers')
  })

  test('returns nothing for props that are absent', () => {
    expect(patchEntries({}, new Set([1]), () => null)).toEqual({})
  })
})

describe('reduceDialog', () => {
  test('opens and closes', () => {
    const open = reduceDialog(noDialog, { type: 'open', dialog: { kind: 'shortcuts' } })
    expect(open.kind).toBe('shortcuts')
    expect(reduceDialog(open, { type: 'close', dialog: open })).toBe(noDialog)
    expect(reduceDialog(noDialog, { type: 'close', dialog: open })).toBe(noDialog)
  })

  test('an answer that comes late closes only the dialog it belongs to', () => {
    const rename = reduceDialog(noDialog, { type: 'open', dialog: { kind: 'emptyTrash' } })
    const asked = reduceDialog(rename, { type: 'open', dialog: { kind: 'shortcuts' } })
    expect(reduceDialog(asked, { type: 'close', dialog: rename })).toBe(asked)
  })

  test('opening replaces the current dialog', () => {
    const next = reduceDialog({ kind: 'shortcuts' }, { type: 'open', dialog: { kind: 'emptyTrash' } })
    expect(next.kind).toBe('emptyTrash')
  })
})
