import { describe, expect, test } from 'vitest'
import { NO_UPLOAD, uploadReducer } from './upload'

describe('chat uploads', () => {
  const file = new File(['x'], 'a.txt')
  const attached = { mediaId: 'm1', media: { id: 'm1', name: 'a.txt', mime: 'text/plain', size: 1, image: false } }
  const started = uploadReducer(NO_UPLOAD, { type: 'start', file })

  test('an upload goes through progress to done, or to failed and can be removed', () => {
    expect(uploadReducer(started, { type: 'progress', file, percent: 40 })).toEqual({ status: 'uploading', file, percent: 40 })
    expect(uploadReducer(started, { type: 'done', file, attached })).toEqual({ status: 'done', attached })
    const failed = uploadReducer(started, { type: 'fail', file })
    expect(failed).toEqual({ status: 'failed', file })
    expect(uploadReducer(failed, { type: 'remove' })).toEqual(NO_UPLOAD)
  })

  test('an upload that was removed does not come back when it finishes', () => {
    expect(uploadReducer(NO_UPLOAD, { type: 'done', file, attached })).toEqual(NO_UPLOAD)
  })

  test('a cancelled or replaced upload never touches the one that runs now', () => {
    const next = new File(['y'], 'b.txt')
    const running = uploadReducer(started, { type: 'start', file: next })
    expect(uploadReducer(running, { type: 'done', file, attached })).toEqual(running)
    expect(uploadReducer(running, { type: 'fail', file })).toEqual(running)
    expect(uploadReducer(running, { type: 'progress', file, percent: 90 })).toEqual(running)
  })
})
