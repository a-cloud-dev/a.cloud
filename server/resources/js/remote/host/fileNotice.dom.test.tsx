import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { toast } from 'sonner'
import { speakThrough } from '@/ui/dom/snackbar'
import { FILE_QUIET_MS } from '../limits.ts'
import { sayFileIsMade } from './fileNotice.ts'

let quiet = () => {}

beforeEach(() => {
  vi.useFakeTimers()
  toast.dismiss()
  quiet = speakThrough(toast)
})

afterEach(() => {
  quiet()
  vi.useRealTimers()
})

const said = () => toast.getToasts().length

test('a file that takes a while is announced until it is there', () => {
  const before = said()
  const done = sayFileIsMade()
  vi.advanceTimersByTime(FILE_QUIET_MS)
  expect(said()).toBe(before + 1)

  done()
  expect(said()).toBe(before)
})

test('a file that is there at once says nothing', () => {
  const before = said()
  const done = sayFileIsMade()
  done()
  vi.advanceTimersByTime(FILE_QUIET_MS * 2)
  expect(said()).toBe(before)
})
