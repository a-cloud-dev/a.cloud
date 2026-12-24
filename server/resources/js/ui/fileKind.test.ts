import { expect, test } from 'vitest'
import { FILE_TYPE_KIND, fileKind } from './fileKind'

test('a type named by an app is the kind that Files shows for such a file', () => {
  const byName = { document: 'a.docx', spreadsheet: 'a.xlsx', presentation: 'a.pptx', pdf: 'a.pdf', picture: 'a.png', file: 'a.unknown' }
  expect(Object.fromEntries(Object.entries(byName).map(([type, name]) => [type, fileKind('', name, false)]))).toEqual(FILE_TYPE_KIND)
})
