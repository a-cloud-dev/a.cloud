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
  moveEntries([entry(2, 'a.txt'), entry(3, 'b.txt')], 1, 9, 'kept')

  visit.mock.calls[0]?.[1].onError({ 'files.3': 'already_exists' })

  expect(failed.mock.calls[0]?.[0]).toMatch(/b\.txt.*already taken/i)
  expect(failed.mock.calls[0]?.[0]).not.toContain('a.txt')
})
