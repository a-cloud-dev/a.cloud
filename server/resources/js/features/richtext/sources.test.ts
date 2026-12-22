import { expect, test } from 'vitest'
import { fileHref, issueHref } from './sources'

test('issues link into their project', () => {
  expect(issueHref('WEB-12')).toBe('/projects/WEB/issues/WEB-12')
})

test('files link to their folder when known', () => {
  expect(fileHref({ id: 9, name: 'a b.pdf', place: { kind: 'folder', id: 3, name: 'Docs' } })).toBe('/files/folders/3?select=9')
  expect(fileHref({ id: 9, name: 'a b.pdf', place: null })).toBe('/files/search?q=a%20b.pdf')
})
