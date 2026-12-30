import { beforeEach, expect, test, vi } from 'vitest'
import { toast } from 'sonner'
import { speakThrough } from '@/ui/dom/snackbar'
import { upload } from '@/features/upload/light'
import { trashEntries } from './lateVisits'

const { failed } = vi.hoisted(() => ({ failed: vi.fn() }))

vi.mock('sonner', () => ({ toast: Object.assign(vi.fn(), { error: failed, dismiss: vi.fn() }) }))
vi.mock('./fileVisits', () => Promise.reject(new Error('offline')))
vi.mock('@/features/upload/uploads', () => Promise.reject(new Error('offline')))

beforeEach(() => {
  speakThrough(toast)
  failed.mockClear()
})

test.each([
  ['deleting', () => trashEntries([])],
  ['uploading', () => upload([], 1)],
])('%s says so when its code does not arrive', async (_, act) => {
  act()
  await vi.waitFor(() => expect(failed).toHaveBeenCalledTimes(1))
  expect(failed.mock.calls[0]?.[0]).toMatch(/something went wrong/i)
})
