import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const PLACES = [
  { id: 1, top: 'own', folders: ['Projects', '2026'] },
  { id: 2, top: 'own', folders: [] },
  { id: 3, top: 'shared', folders: [] },
  { id: 4, top: 'team', folders: ['Harbour office', 'Contracts of the crane drivers', 'Winter'] },
  { id: 1001, top: 'shared', folders: ['Tide tables'] },
]

async function start(page: Page) {
  const asked: number[][] = []
  const told: string[] = []
  await page.route('**/files/locations?*', async (route) => {
    const ids = new URL(route.request().url()).searchParams.get('ids')?.split(',').map(Number) ?? []
    asked.push(ids)
    await route.fulfill({ json: PLACES.filter(({ id }) => ids.includes(id)) })
  })
  await enter(page)
  page.on('request', (request) => {
    if (request.method() !== 'GET') told.push(request.url())
  })
  await page.goto('/apps/easel/recent')
  return { asked, told }
}

const placeIn = (page: Page, list: string, at: number) => page.getByRole('list', { name: list }).getByRole('listitem').nth(at).locator('[data-slot="file-place"]')

test('rows and tiles say where a file lies, asked for once for all in view, and the app does not learn it', async ({ page }) => {
  const { asked, told } = await start(page)
  await expect(placeIn(page, 'Recent', 0)).toHaveText('Projects / 2026')
  await expect(placeIn(page, 'Recent', 1)).toHaveText('My files')
  await expect(placeIn(page, 'Recent', 2)).toHaveText('Shared with me')
  await expect(placeIn(page, 'All', 0)).toHaveText('Tide tables')
  await expect(placeIn(page, 'Recent', 4)).toBeEmpty()
  expect(asked).toHaveLength(1)
  expect(asked[0]?.toSorted((one, other) => one - other).slice(0, 11)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 1001])
  expect(asked[0]).not.toContain(1120)

  await page.getByRole('list', { name: 'All' }).getByRole('listitem').last().scrollIntoViewIfNeeded()
  await expect.poll(() => asked.flat()).toContain(1120)
  expect(new Set(asked.flat()).size).toBe(asked.flat().length)
  expect(told).toEqual([])
})

test('a long place is cut at the front, whole in the hint, and its line does not move', async ({ page }) => {
  await start(page)
  const place = placeIn(page, 'Recent', 3)
  await expect(place).toContainText('Winter')
  const last = place.getByText('Winter')
  expect(await last.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true)
  const front = place.getByText('Harbour office')
  expect(await front.evaluate((element) => element.scrollWidth > element.clientWidth)).toBe(true)
  await last.hover()
  await expect(page.getByRole('tooltip')).toHaveText('Harbour office / Contracts of the crane drivers / Winter')
  const heights = await page.getByRole('list', { name: 'Recent' }).getByRole('listitem').evaluateAll((tiles) => tiles.map((tile) => tile.getBoundingClientRect()).map(({ top, height }) => [top, height]))
  expect(new Set(heights.map(String)).size).toBe(new Set(heights.map(([top]) => top)).size)
})
