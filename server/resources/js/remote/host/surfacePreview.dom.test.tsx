import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { PREVIEWS_AT_ONCE } from '../limits.ts'
import { surfacePreview } from './surfacePreview.ts'

const DRIVE = '/apps/boards/drive/u/inline/12?signature=a'

let asked: string[] = []
let status: Record<string, number> = {}

beforeEach(() => {
  asked = []
  status = {}
  vi.stubGlobal('fetch', async (url: string, { method = 'GET' }: RequestInit) => {
    asked.push(`${method} ${url}`)
    return new Response(method === 'HEAD' ? null : new Blob(['picture']), { status: status[method] ?? 200, headers: { ETag: '"v7"' } })
  })
  vi.stubGlobal('createImageBitmap', async () => ({ width: 200, height: 100, close: () => undefined }))
})

afterEach(() => vi.unstubAllGlobals())

test.each([
  [1, 256],
  [96, 256],
  [256, 256],
  [257, 1024],
  [1024, 1024],
])('a picture of %i pixels is asked for in the size %i, after the check that reading has', async (size, step) => {
  vi.stubGlobal('OffscreenCanvas', class {
    getContext = () => ({ drawImage: () => undefined })
    convertToBlob = async () => new Blob(['small'])
  })
  expect(await surfacePreview(DRIVE, size)).toBeInstanceOf(Blob)
  expect(asked).toEqual([`HEAD ${DRIVE}`, `GET /files/12/thumbnail?size=${step}&v=v7`])
})

test('a file that may not be read has no picture either', async () => {
  status = { HEAD: 404 }
  await expect(surfacePreview(DRIVE, 96)).rejects.toThrow('404')
  expect(asked).toEqual([`HEAD ${DRIVE}`])
})

test('no picture where Files has none, and none of a file that is not in Files', async () => {
  status = { GET: 404 }
  expect(await surfacePreview(DRIVE, 256)).toBeNull()
  asked = []
  expect(await surfacePreview('/apps/boards/files/abc?signature=a', 256)).toBeNull()
  expect(asked).toEqual([])
})

test('a list of many is asked for a few at a time, and one that fails holds up nobody', async () => {
  let open = 0
  let most = 0
  vi.stubGlobal('fetch', async (url: string, { method }: RequestInit) => {
    if (method === 'HEAD') most = Math.max(most, (open += 1))
    await Promise.resolve()
    if (method === 'GET') open -= 1
    if (url.includes('/3/thumbnail')) return new Response(null, { status: 500 })
    return new Response(method === 'HEAD' ? null : new Blob(['picture']), { headers: { ETag: '"v"' } })
  })
  const answers = await Promise.allSettled(Array.from({ length: 30 }, (_, at) => surfacePreview(`/apps/boards/drive/u/inline/${at}?s=a`, 256)))
  expect(answers.filter((answer) => answer.status === 'rejected')).toHaveLength(1)
  expect(most).toBe(PREVIEWS_AT_ONCE)
})
