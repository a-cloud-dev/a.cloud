import { describe, expect, test } from 'vitest'
import type { OpenerApp, Openers } from '@/types/api'
import { appsFor, choose, extensionOf } from './match'

const app = (id: string, extensions: string[], types: string[] = []): OpenerApp => ({ id, name: id, logo: null, extensions, types, creates: [] })
const writer = app('writer', ['docx'])
const other = app('other', ['docx'], ['text/plain'])
const file = (name: string, mime = 'application/octet-stream') => ({ name, mime, isDir: false })
const openers = (apps: OpenerApp[], defaults: Record<string, string> = {}): Openers => ({ apps, defaults })

describe('the app that opens a file', () => {
  test('is found by the extension or the type, never for a folder', () => {
    expect(extensionOf('A.Report.DOCX')).toBe('docx')
    expect(extensionOf('.hidden')).toBe('')
    expect(appsFor(openers([writer, other]), file('notes', 'text/plain'))).toEqual([other])
    expect(appsFor(openers([writer]), { name: 'a.docx', mime: '', isDir: true })).toEqual([])
  })

  test('is the only one, the default, or asked for', () => {
    expect(choose(openers([writer]), file('a.docx'))).toEqual({ kind: 'app', app: writer })
    expect(choose(openers([writer, other]), file('a.docx'))).toEqual({ kind: 'ask', apps: [writer, other] })
    expect(choose(openers([writer, other], { docx: 'other' }), file('a.docx'))).toEqual({ kind: 'app', app: other })
    expect(choose(openers([writer, other], { docx: 'removed' }), file('a.docx')).kind).toBe('ask')
    expect(choose(openers([writer]), file('a.png'))).toEqual({ kind: 'none' })
    expect(choose(undefined, file('a.docx'))).toEqual({ kind: 'none' })
  })
})
