import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test } from 'vitest'
import { UploadIcon } from 'lucide-react'
import { FileButton } from './FileButton'
import { TagChip } from './kit'

test('one button picks a file, with its label or as an icon that keeps the name', () => {
  const labelled = renderToStaticMarkup(<FileButton icon={UploadIcon} label="Choose" accept=".csv" onPick={() => undefined} />)
  expect(labelled).toContain('accept=".csv"')
  expect(labelled).toMatch(/<svg[\s\S]*Choose<\/button>/)
  expect(renderToStaticMarkup(<FileButton variant="icon" icon={UploadIcon} label="Choose" onPick={() => undefined} />)).toContain('aria-label="Choose"')
})

test('a counted chip says whether it is mine and who is behind it', () => {
  const html = renderToStaticMarkup(<TagChip label="👍 3" selected hint="Ada and Lin" onClick={() => undefined} />)
  expect(html).toContain('aria-pressed="true"')
  expect(html).toContain('title="Ada and Lin"')
})
