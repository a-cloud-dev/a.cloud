import { afterEach, expect, test, vi } from 'vitest'
import { downloadArchive } from './archive'

const clicked = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => undefined)

function answers(status: number): void {
  vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response(null, { status }))))
}

afterEach(() => {
  clicked.mockClear()
  vi.unstubAllGlobals()
})

test('a zip that is allowed is downloaded', async () => {
  answers(200)
  expect(await downloadArchive([1, 2])).toBeNull()
  expect(clicked).toHaveBeenCalledOnce()
})

test('too much for one zip is said and nothing is saved', async () => {
  answers(422)
  expect(await downloadArchive([1, 2])).toBe('files.archive.tooMuch')
  expect(clicked).not.toHaveBeenCalled()
})

test('files that may not be read are not a download', async () => {
  answers(403)
  expect(await downloadArchive([1])).toBe('error.forbidden')
  expect(clicked).not.toHaveBeenCalled()
})

test('a server that does not answer is said', async () => {
  vi.stubGlobal('fetch', vi.fn(() => Promise.reject(new Error('offline'))))
  expect(await downloadArchive([1])).toBe('error.network')
})
