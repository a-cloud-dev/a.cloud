import { beforeEach, expect, test, vi } from 'vitest'
import { CAUGHT_UP, NEW_EDITION } from '@/http/news'
import { reloadForNews } from './reloadForNews'

const { reload } = vi.hoisted(() => ({ reload: vi.fn((_: { only: string[] }) => undefined) }))

vi.mock('@inertiajs/react', () => ({ router: { reload } }))

const notes = { id: 'notes', development: '1.0.0-dev.1' }
const asked = () => reload.mock.calls.flatMap(([{ only }]) => only)

beforeEach(() => reload.mockClear())

test('a new edition is drawn by the open page of that app and by no other', () => {
  reloadForNews(`${NEW_EDITION}notes`, false, notes)
  expect(asked()).toEqual(['data'])

  reload.mockClear()
  reloadForNews(`${NEW_EDITION}notes`, false, { id: 'chat' })
  reloadForNews(`${NEW_EDITION}notes`, false)
  expect(asked()).toEqual([])
})

test('a page that was hidden shows what changed meanwhile only while its app is developed', () => {
  reloadForNews(CAUGHT_UP, false, notes)
  expect(asked()).toContain('data')

  reload.mockClear()
  reloadForNews(CAUGHT_UP, false, { id: 'notes', development: null })
  expect(asked()).toEqual(['notifications'])
})
