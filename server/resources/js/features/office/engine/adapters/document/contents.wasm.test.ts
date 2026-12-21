import { execFileSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test } from 'vitest'
import { openCorpus, openWordBytes, wasmBuilt } from '@/ui/editor/testing/realEngine'
import { contentsOptions } from './contents'

function documentXml(bytes: Uint8Array): string {
  const folder = mkdtempSync(join(tmpdir(), 'acloud-word-contents-'))
  try {
    const file = join(folder, 'contents.docx')
    writeFileSync(file, bytes)
    return execFileSync('unzip', ['-p', file, 'word/document.xml'], { encoding: 'utf8' })
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
}

test.skipIf(!wasmBuilt)('saved DOCX keeps one native configurable table of contents after reopen and replacement', async () => {
  const session = await openCorpus()
  const original = documentXml(await session.save('docx'))
  const first = contentsOptions({ title: 'Quarterly navigation', levels: 2, pageNumbers: false, hyperlinks: true }, 'Contents')
  expect(await session.run('caret.docStart')).toBe(true)
  expect(await session.run('references.toc', first)).toBe(true)
  const bytes = await session.save('docx')
  const inserted = documentXml(bytes)
  expect(inserted).toContain('Quarterly navigation')
  expect(inserted).toMatch(/TOC\s+\\o[^<]*1-2[^<]*\\h[^<]*\\n/)
  const reopened = await openWordBytes('contents.docx', bytes)
  const second = contentsOptions({ title: 'Final navigation', levels: 1, pageNumbers: true, hyperlinks: false }, 'Contents')
  expect(await reopened.run('references.toc', second)).toBe(true)
  const replaced = documentXml(await reopened.save('docx'))
  expect(replaced).toContain('Final navigation')
  expect(replaced).not.toContain('Quarterly navigation')
  expect(replaced.match(/TOC\s+\\o/g)).toHaveLength(1)
  expect(replaced).toMatch(/TOC\s+\\o[^<]*1-1/)
  expect(replaced).not.toMatch(/TOC[^<]*\\[hn]/)
  const firstBodyText = original.match(/<w:t(?:\s[^>]*)?>([^<]{10,})<\/w:t>/)?.[1]
  expect(firstBodyText).toBeDefined()
  expect(replaced).toContain(firstBodyText)
})
