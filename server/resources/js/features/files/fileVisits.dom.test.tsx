import { beforeEach, expect, test, vi } from 'vitest'
import type { FileEntry } from '@/types/api'
import { toast } from 'sonner'
import { speakThrough } from '@/ui/dom/snackbar'
import { moveEntries, trashEntries } from './fileVisits'

const { visit, failed } = vi.hoisted(() => ({ visit: vi.fn(), failed: vi.fn() }))

vi.mock('@inertiajs/react', () => ({ router: { visit, on: vi.fn() } }))
vi.mock('sonner', () => ({ toast: Object.assign(vi.fn(), { error: failed, dismiss: vi.fn() }) }))

const entry = (id: number, name: string): FileEntry => ({ id, name, isDir: false, size: 1, mime: 'text/plain', etag: 'e', modifiedAt: 0, createdAt: 0, trashedAt: null, modifiedBy: null, place: null, owner: { id: 1, username: 'ada', displayName: 'Ada' }, canEdit: true, canDelete: true, canShare: true, isShared: false, isMount: false, isStarred: false, hasThumbnail: false })

beforeEach(() => {
  speakThrough(toast)
  visit.mockClear()
  failed.mockClear()
})

test('several files are sent in one visit with the list of their ids', () => {
  trashEntries([entry(2, 'a.txt'), entry(3, 'b.txt')])

  expect(visit).toHaveBeenCalledTimes(1)
  expect(visit.mock.calls[0]?.[0]).toBe('/files/actions')
  expect(visit.mock.calls[0]?.[1]).toMatchObject({ method: 'post', data: { action: 'trash', ids: [2, 3] } })
})

test('a refusal names the files it happened to and why', () => {
  moveEntries([entry(2, 'a.txt'), entry(3, 'b.txt')], 1, { id: 9, name: 'kept', owner: 1 })

  visit.mock.calls[0]?.[1].onError({ 'files.3': 'already_exists' })

  expect(failed.mock.calls[0]?.[0]).toMatch(/b\.txt.*already taken/i)
  expect(failed.mock.calls[0]?.[0]).not.toContain('a.txt')
})

test('undo is offered only where a move changes no owner', () => {
  const moved = (from: number, to: number) => {
    vi.mocked(toast).mockClear()
    const one = entry(2, 'a.txt')
    moveEntries([{ ...one, owner: { ...one.owner, id: from } }], 1, { id: 9, name: 'kept', owner: to })
    visit.mock.calls.at(-1)?.[1].onSuccess()
    return vi.mocked(toast).mock.calls[0]?.[1]?.action
  }

  expect(moved(1, 1)).toMatchObject({ label: 'Undo' })
  expect(moved(40, 40)).toMatchObject({ label: 'Undo' })
  expect(moved(1, 40)).toBeUndefined()
  expect(moved(40, 1)).toBeUndefined()
})

test('a delete offers undo only where the server says it works, and else names whose trash it is', () => {
  const told = (trashed: { restorable: boolean; owner: string | null }) => {
    vi.mocked(toast).mockClear()
    trashEntries([entry(2, 'a.txt')])
    visit.mock.calls.at(-1)?.[1].onSuccess({ flash: { trashed } })
    return vi.mocked(toast).mock.calls[0]
  }

  expect(told({ restorable: true, owner: null })?.[1]?.action).toMatchObject({ label: 'Undo' })
  expect(told({ restorable: false, owner: 'Ada' })?.[0]).toBe('Moved to Ada’s trash')
  expect(told({ restorable: false, owner: 'Ada' })?.[1]?.action).toBeUndefined()
  expect(told({ restorable: false, owner: null })?.[0]).toBe('Moved to the trash of their owners')
})
