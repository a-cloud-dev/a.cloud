import { expect, test, vi } from 'vitest'
import { lateFor, prepareLateParts } from './lateParts.ts'

const asked = vi.hoisted((): string[] => [])

vi.mock('./openParts.ts', async (original) => {
  asked.push('open')
  return original()
})
vi.mock('./rareParts.ts', async (original) => {
  asked.push('rare')
  return original()
})
vi.mock('./pickers.tsx', async (original) => {
  asked.push('pickers')
  return original()
})

test('a page waits only for the small file it needs, the rest comes after it', async () => {
  expect(lateFor(['Page', 'Table', 'Calendar'])).toBeUndefined()

  await lateFor(['Page', 'FileBar', 'Surface'])
  expect(asked).toEqual(['open'])
  expect(lateFor(['Surface'])).toBeUndefined()

  await lateFor(['Form', 'DateField', 'FileField'])
  expect(asked).toEqual(['open', 'pickers'])

  await prepareLateParts()
  expect(asked).toEqual(['open', 'pickers', 'rare'])
  expect(lateFor(['Ribbon', 'Surface'])).toBeUndefined()
}, 20_000)
