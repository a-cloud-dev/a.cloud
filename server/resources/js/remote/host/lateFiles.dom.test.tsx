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

test('a page with an open file waits for the small file only, the rest comes after it', async () => {
  expect(lateFor(['Page', 'Table', 'Calendar'])).toBeUndefined()

  await lateFor(['Page', 'FileBar', 'Surface'])
  expect(asked).toEqual(['open'])
  expect(lateFor(['Surface'])).toBeUndefined()

  await prepareLateParts()
  expect(asked).toEqual(['open', 'rare'])
  expect(lateFor(['Ribbon', 'Surface'])).toBeUndefined()
}, 20_000)
