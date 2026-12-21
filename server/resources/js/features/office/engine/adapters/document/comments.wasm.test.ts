import { describe, expect, test } from 'vitest'
import { corpusBytes, openWordBytes, wasmBuilt } from '@/ui/editor/testing/realEngine'
import { readComments } from './CommentsPanel'

describe.skipIf(!wasmBuilt)('native Word comments', () => {
  test('adds a comment to selected text and reopens it from DOCX bytes', async () => {
    const name = 'doc-default.docx'
    const session = await openWordBytes(name, await corpusBytes(name))
    expect(await session.run('text.insert', { text: 'Review this paragraph.' })).toBe(true)
    const at = (off: number) => ({ story: 'body', path: [0], off })
    await session.run('select.range', { anchor: at(0), focus: at(6) })
    expect(await session.run('review.newComment', { text: 'Check the wording.' })).toBe(true)
    const original = readComments(await session.query('review.comments'))
    expect(session.commands()).toEqual(expect.arrayContaining([
      expect.objectContaining({ id: 'review.newComment' }),
      expect.objectContaining({ id: 'review.comments' }),
    ]))
    expect(original).toMatchObject([{ text: 'Check the wording.' }])
    const reopened = await openWordBytes(name, await session.save('docx'))
    expect(readComments(await reopened.query('review.comments'))).toEqual(original)
    const revision = session.state().revision
    expect(await session.undo()).toBe(true)
    expect(session.state().revision).not.toBe(revision)
    expect(readComments(await session.query('review.comments'))).toEqual([])
    expect(await session.redo()).toBe(true)
    expect(readComments(await session.query('review.comments'))).toEqual(original)
    session.dispose()
    reopened.dispose()
  })
})
