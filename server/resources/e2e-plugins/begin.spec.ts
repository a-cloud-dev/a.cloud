import { expect, test, type FileChooser, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const SHEET = '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="260"><rect width="200" height="260" fill="#fff"/><rect x="20" y="24" width="110" height="14" fill="#4f5bd5"/><path d="M20 60h160M20 78h160M20 96h120M20 130h160M20 148h160M20 166h90" stroke="#9aa0a6" stroke-width="6"/></svg>'

const choosers: FileChooser[] = []

test.beforeEach(async ({ page }) => {
  choosers.length = 0
  page.on('filechooser', (chooser) => choosers.push(chooser))
  await page.route('**/plugin-surface/easel/*/files/*', (route) => (route.request().url().endsWith('/sheet.svg') ? route.fulfill({ contentType: 'image/svg+xml', body: SHEET }) : route.fulfill({ status: 404 })))
  await enter(page)
  await page.goto('/apps/easel/begin')
})

const line = (page: Page) => page.getByRole('list', { name: 'New' })
const tile = (page: Page, name: string) => line(page).getByRole('button', { name, exact: true })
const told = (page: Page, words: string) => expect(page.getByText(`Told ${words}`, { exact: true })).toBeVisible()
const tops = (page: Page) => line(page).evaluate((list) => new Set([...list.children].map((item) => item.getBoundingClientRect().top)).size)

test('ways to begin and templates stand in one line without a frame, and tell what was pressed', async ({ page }) => {
  await expect(page.locator('iframe')).toHaveCount(0)
  await expect(line(page).getByRole('listitem')).toHaveCount(14)
  expect(await tops(page)).toBe(1)
  await expect(tile(page, 'Letter').locator('[data-slot="thumbnail"]')).toHaveJSProperty('naturalWidth', 200)
  await tile(page, 'Letter').click()
  await told(page, 'Letter')
  await tile(page, 'From a.cloud').click()
  await told(page, 'files')
})

test('a long title takes two lines, and the tiles of a line stay equally high', async ({ page }) => {
  await line(page).getByRole('listitem').first().waitFor()
  const seen = await line(page).evaluate((list) =>
    [...list.children].map((item) => {
      const [tile, title] = [item.querySelector('[data-slot="tile"]'), item.querySelector('[data-slot="tile-title"]')]
      return { height: tile?.getBoundingClientRect().height ?? 0, title: title?.getBoundingClientRect().height ?? 0, top: title?.getBoundingClientRect().top ?? 0, name: title?.textContent ?? '' }
    }),
  )
  expect(new Set(seen.map(({ height }) => Math.round(height))).size).toBe(1)
  expect(new Set(seen.map(({ top }) => Math.round(top))).size).toBe(1)
  const [short, long] = [seen.find(({ name }) => name === 'Letter'), seen.find(({ name }) => name.startsWith('Combine'))]
  expect(long?.title ?? 0).toBeGreaterThan((short?.title ?? 0) * 1.8)
  expect(long?.title ?? 0).toBeLessThan((short?.title ?? 0) * 2.2)
})

test('the line goes on with the arrows, and all of it stands below each other when the app wants', async ({ page }) => {
  await expect(page.getByRole('button', { name: 'Previous page' })).toHaveCount(0)
  await page.getByRole('button', { name: 'Next page' }).click()
  await expect(page.getByRole('button', { name: 'Previous page' })).toBeVisible()
  await tile(page, 'Notes').scrollIntoViewIfNeeded()
  await expect(page.getByRole('button', { name: 'Next page' })).toHaveCount(0)
  await expect(tile(page, 'Notes').locator('[data-slot="thumbnail"]')).toHaveCount(0)
  await page.getByRole('button', { name: 'All templates' }).click()
  await expect(page.getByRole('button', { name: 'Previous page' })).toHaveCount(0)
  expect(await tops(page)).toBeGreaterThan(1)
})

test('the keys walk through the tiles, and Tab leaves them', async ({ page }) => {
  await tile(page, 'Blank document').focus()
  await page.keyboard.press('ArrowRight')
  await expect(tile(page, 'From a.cloud')).toBeFocused()
  await page.keyboard.press('End')
  await expect(tile(page, 'Notes')).toBeFocused()
  await expect(tile(page, 'Notes')).toBeInViewport({ ratio: 1 })
  await page.keyboard.press('Enter')
  await told(page, 'Notes')
  await expect(tile(page, 'Notes')).toBeFocused()
  await page.keyboard.press('Home')
  await expect(tile(page, 'Blank document')).toBeFocused()
  await expect(line(page).locator('[tabindex="0"]')).toHaveCount(1)

  await page.getByRole('button', { name: 'All templates' }).click()
  await expect.poll(() => tops(page)).toBeGreaterThan(1)
  await tile(page, 'Blank document').focus()
  await page.keyboard.press('ArrowDown')
  const [first, below] = await Promise.all([tile(page, 'Blank document').boundingBox(), page.locator(':focus').boundingBox()])
  expect(below?.x).toBe(first?.x)
  expect(below?.y ?? 0).toBeGreaterThan(first?.y ?? 0)
})

test('a tile or a row opens the file chooser of the device and hands over the file', async ({ page }) => {
  await tile(page, 'From this device').click()
  await expect.poll(() => choosers.length).toBe(1)
  await choosers[0]?.setFiles({ name: 'scan.pdf', mimeType: 'application/pdf', buffer: Buffer.from('%PDF-1.4') })
  await told(page, 'scan.pdf')
  await page.getByRole('list', { name: 'Ways' }).getByText('From this device').click()
  await expect.poll(() => choosers.length).toBe(2)
  await choosers[1]?.setFiles({ name: 'any.txt', mimeType: 'text/plain', buffer: Buffer.from('any') })
  await told(page, 'row 1')
})
