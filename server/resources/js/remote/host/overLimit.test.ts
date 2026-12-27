import { afterEach, expect, test, vi } from 'vitest'
import { createOverLimit } from './overLimit.ts'

afterEach(() => vi.restoreAllMocks())

test('in development the author reads once per place what was over its limit', () => {
  const warned = vi.spyOn(console, 'warn').mockReturnValue()
  const tell = createOverLimit({ id: 'mail', development: 'http://localhost:4000' })
  tell({ type: 'ListItem', prop: 'title', length: 600, limit: 500, is: 'text' })
  tell({ type: 'ListItem', prop: 'title', length: 700, limit: 500, is: 'text' })
  tell({ type: 'Table', prop: 'rows', length: 2100, limit: 2000, is: 'list' })
  expect(warned.mock.calls.map(([line]) => line)).toEqual([
    'plugin mail: ListItem.title has 600 characters, a page shows 500. A person sees it shortened, acloud-plugin check refuses it.',
    'plugin mail: Table.rows has 2100 entries, a page shows 2000. A person sees it shortened, acloud-plugin check refuses it.',
  ])
})

test('a person using the app has nothing in the console', () => {
  const warned = vi.spyOn(console, 'warn').mockReturnValue()
  createOverLimit({ id: 'mail' })({ type: 'ListItem', prop: 'title', length: 600, limit: 500, is: 'text' })
  expect(warned).not.toHaveBeenCalled()
})
