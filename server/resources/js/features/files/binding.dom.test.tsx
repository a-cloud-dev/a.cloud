import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { FileEntry } from '@/types/api'

const prefetch = vi.fn()
vi.mock('@inertiajs/react', () => ({ router: { prefetch }, config: { get: () => 75 } }))

const { dropPrefetch, prefetchFolder } = await import('./binding')

const folder = (id: number): FileEntry => ({ id, name: 'Folder', isDir: true, size: 0, mime: '', etag: '', modifiedAt: 0, createdAt: 0, trashedAt: null, owner: { id: 1, username: 'ada', displayName: 'Ada' }, modifiedBy: null, canEdit: true, canDelete: true, canShare: true, isMount: false, isStarred: false, isShared: false, hasThumbnail: false, place: null })

beforeEach(() => vi.useFakeTimers())
afterEach(() => {
  vi.useRealTimers()
  prefetch.mockClear()
})

test('a folder is fetched ahead only when the pointer rests on it, as a link does', () => {
  prefetchFolder(folder(1))
  vi.advanceTimersByTime(40)
  dropPrefetch()
  prefetchFolder(folder(2))
  vi.advanceTimersByTime(74)
  expect(prefetch).not.toHaveBeenCalled()
  vi.advanceTimersByTime(1)
  expect(prefetch).toHaveBeenCalledTimes(1)
  expect(prefetch.mock.calls[0]?.[0]).toBe('/files/folders/2')
})
