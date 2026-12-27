import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { http } from '@inertiajs/react'
import { createPlaces } from './places.ts'

const asked: string[] = []

beforeEach(() => {
  vi.useFakeTimers()
  vi.spyOn(http.getClient(), 'request').mockImplementation(async ({ url }) => {
    asked.push(url)
    if (url.endsWith('=404')) throw new Error('gone')
    const ids = new URL(url, 'http://cloud.test').searchParams.get('ids')?.split(',').map(Number) ?? []
    return { status: 200, headers: {}, data: JSON.stringify(ids.filter((id) => id !== 3).map((id) => ({ id, top: 'own', folders: [`Folder ${id}`] }))) }
  })
})
afterEach(() => {
  asked.length = 0
  vi.restoreAllMocks()
  vi.useRealTimers()
})

const settle = () => vi.advanceTimersByTimeAsync(100)

test('what comes into view together is asked for at once, each file once, at most 200 in one go', async () => {
  const places = createPlaces()
  for (let id = 1; id <= 250; id += 1) places.ask(id)
  places.ask(7)
  await settle()
  expect(asked.map((url) => url.split(',').length)).toEqual([200, 50])
  expect([places.get().get(7)?.folders, places.get().has(3), places.get().size]).toEqual([['Folder 7'], false, 249])

  places.ask(251)
  await settle()
  expect(asked.at(-1)).toBe('/files/locations?ids=251')
})

test('nothing stands there when there is no answer, and it can be asked for again', async () => {
  const places = createPlaces()
  places.ask(404)
  await settle()
  expect(places.get().size).toBe(0)
  places.ask(5)
  await settle()
  expect(places.get().get(5)?.folders).toEqual(['Folder 5'])
})
