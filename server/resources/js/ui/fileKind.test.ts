import { expect, test } from 'vitest'
import { FILE_TYPE_KIND, fileKind, KIND_ICON } from './fileKind'
import { PLUGIN_ICON_GLYPHS } from './pluginIcons'

test('a type named by an app is the kind that Files shows for such a file', () => {
  const byName = { document: 'a.docx', spreadsheet: 'a.xlsx', presentation: 'a.pptx', pdf: 'a.pdf', picture: 'a.png', file: 'a.unknown' }
  expect(Object.fromEntries(Object.entries(byName).map(([type, name]) => [type, fileKind('', name, false)]))).toEqual(FILE_TYPE_KIND)
})

test('documents, spreadsheets, presentations and PDFs are the same drawing in Files and in the icons an app names', () => {
  const kinds = { document: 'doc', spreadsheet: 'sheet', presentation: 'slides', pdf: 'pdf' } as const
  for (const type of ['document', 'spreadsheet', 'presentation', 'pdf'] as const) expect(PLUGIN_ICON_GLYPHS[type]).toBe(KIND_ICON[kinds[type]])
})
