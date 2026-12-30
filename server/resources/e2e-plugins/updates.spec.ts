import { expect, test, type Page, type Request } from '@playwright/test'
import { painted, timePasses } from '../e2e/support/moments.ts'
import { enter, requestLog, update } from './shell.ts'

test.beforeEach(async ({ page }) => {
  await enter(page)
})

const editor = (page: Page) => page.locator('.ProseMirror')

const kept = (page: Page, words: string) => expect(page.getByText(`"text":"${words}"`)).toBeVisible()

const editions = async (page: Page) => new Set((await requestLog(page)).filter((line) => line.includes('/showcase/bundle/'))).size

const editionOf = (request: Request): string | undefined => request.headers()['x-plugin-edition']

async function hearsOfTheUpdateWhileWriting(page: Page, words: string): Promise<void> {
  const firstLetter = page.waitForRequest((request) => editionOf(request) !== undefined)
  await page.keyboard.type(words.slice(0, 5), { delay: 40 })
  const before = editionOf(await firstLetter)

  const knowsOfTheUpdate = page.waitForRequest((request) => ![undefined, before].includes(editionOf(request)))
  await update(page)
  await page.keyboard.type(words.slice(5), { delay: 40 })
  await knowsOfTheUpdate
}

async function reloadAgainIfTheQuestionWasWithdrawn(page: Page, words: string): Promise<void> {
  await page.evaluate(() => Object.assign(window, { isBefore: true }))
  if (await page.reload({ timeout: 10_000 }).then(() => true, () => false)) return
  expect(await page.evaluate(() => 'isBefore' in window)).toBe(true)
  await expect(editor(page)).toHaveText(words)
  await page.reload()
}

async function writeAround(page: Page): Promise<void> {
  await page.goto('/apps/showcase/draft')
  await expect(editor(page)).toHaveAttribute('contenteditable', 'true')
  await editor(page).click()
  await page.keyboard.type('Pier 4 opens at noon', { delay: 30 })
  for (const _ of ' at noon') await page.keyboard.press('ArrowLeft')
}

test('whoever writes goes on at the same place without a click when the app is updated', async ({ page }) => {
  await writeAround(page)
  const before = await editor(page).elementHandle()

  await update(page)
  await expect.poll(() => before?.evaluate((element) => element.isConnected)).toBe(false)
  await expect(editor(page)).toBeFocused()
  await expect(editor(page)).toHaveAttribute('contenteditable', 'true')
  await page.keyboard.type(' again', { delay: 30 })

  await expect(editor(page)).toHaveText('Pier 4 opens again at noon')
  await expect(page.getByText('This app was updated')).toHaveCount(0)
  await expect(page.getByText(/"text":"Pier 4 opens again at noon"/)).toBeVisible({ timeout: 15_000 })
})

test('letters still on their way when the app is updated are in the text', async ({ page }) => {
  await writeAround(page)
  const before = await editor(page).elementHandle()
  await kept(page, 'Pier 4 opens at noon')
  await page.request.post('/__mock/rooms/slow?line=700')
  await page.keyboard.type(' again', { delay: 30 })

  await update(page)
  await expect.poll(() => before?.evaluate((element) => element.isConnected)).toBe(false)

  await expect(editor(page)).toHaveAttribute('contenteditable', 'true', { timeout: 15_000 })
  await page.request.post('/__mock/rooms/slow?')
  await page.reload()
  await expect(editor(page)).toHaveText('Pier 4 opens again at noon')
})

test('letters still on their way are in the text when somebody reloads before the page hears of the update', async ({ page }) => {
  await writeAround(page)
  await kept(page, 'Pier 4 opens at noon')
  await page.request.post('/__mock/rooms/slow?line=700')
  await page.keyboard.type(' again', { delay: 30 })

  await update(page)
  await reloadAgainIfTheQuestionWasWithdrawn(page, 'Pier 4 opens again at noon')

  await expect(editor(page)).toHaveAttribute('contenteditable', 'true', { timeout: 15_000 })
  await page.request.post('/__mock/rooms/slow?')
  await expect(editor(page)).toHaveText('Pier 4 opens again at noon')
  expect(await editions(page)).toBe(2)
  await kept(page, 'Pier 4 opens again at noon')
  await page.reload()
  await expect(editor(page)).toHaveText('Pier 4 opens again at noon')
})

test('whoever wrote offline while the app was updated keeps every word and can go on', async ({ page, context, request }) => {
  await writeAround(page)
  await kept(page, 'Pier 4 opens at noon')
  const refused = page.waitForResponse((response) => response.url().endsWith('/live/draft/1/join') && response.status() === 409)
  await context.setOffline(true)
  await page.keyboard.type(' again', { delay: 30 })
  await request.post('/__mock/plugins/update?unheard')

  await context.setOffline(false)
  await refused

  await expect.poll(() => editions(page)).toBe(2)
  await expect(editor(page)).toHaveAttribute('contenteditable', 'true', { timeout: 15_000 })
  await expect(editor(page)).toHaveText('Pier 4 opens again at noon')
  await page.keyboard.type(' today', { delay: 30 })
  await expect(page.getByText(/"text":"Pier 4 opens again today at noon"/)).toBeVisible({ timeout: 15_000 })
})

test('whoever comes back with a form token that ran out writes on, and is not told that access was withdrawn', async ({ page, context }) => {
  await writeAround(page)
  await kept(page, 'Pier 4 opens at noon')
  await context.addCookies([{ name: 'XSRF-TOKEN', value: 'ran-out', url: new URL('/', page.url()).href }])
  const refused = page.waitForResponse((response) => response.url().endsWith('/live/draft/1/ops') && response.status() === 403)

  await page.keyboard.type(' again', { delay: 30 })
  await refused

  await expect(page.getByText(/"text":"Pier 4 opens again at noon"/)).toBeVisible({ timeout: 15_000 })
  await expect(page.getByText('You can no longer write here')).toHaveCount(0)
  await expect(editor(page)).toHaveAttribute('contenteditable', 'true')
})

test('a text that cannot be opened again after an update says so', async ({ page }) => {
  await writeAround(page)
  await page.route('**/apps/showcase/draft', (route) => route.abort())

  await update(page)

  await expect(page.getByText('This app was updated. Reload the page to go on writing.')).toBeVisible()
  await expect(editor(page)).toHaveText('Pier 4 opens at noon')
  await expect(editor(page)).toHaveAttribute('contenteditable', 'false')
})

test('a page takes the update as soon as nothing on it is unsaved any more', async ({ page }) => {
  await page.goto('/apps/showcase/answer')
  await page.getByLabel('Your answer').fill('Yes, at eight')
  expect(await editions(page)).toBe(1)

  await update(page)
  await page.getByRole('button', { name: 'Send' }).click()

  await expect(page.getByText('Sent Yes, at eight')).toBeVisible()
  await expect.poll(() => editions(page)).toBe(2)
  await page.getByLabel('Your answer').fill('And bring the oars')
  await page.getByRole('button', { name: 'Send' }).click()
  await expect(page.getByText('Sent Yes, at eight, And bring the oars')).toBeVisible()
})

test('whoever stops to think for ten minutes in a plain field loses no letter to an update', async ({ page }) => {
  await page.clock.install()
  await page.goto('/apps/showcase/echo')
  const note = page.getByLabel('Note', { exact: true })
  await note.click()
  await hearsOfTheUpdateWhileWriting(page, 'Pier 4 is')

  await page.clock.fastForward('10:00')
  await page.keyboard.type(' open', { delay: 40 })

  await expect(note).toBeFocused()
  await expect(note).toHaveValue('Pier 4 is open')
  expect(await editions(page)).toBe(1)
  await note.blur()
  await timePasses(page, 1000)
  await expect.poll(() => editions(page)).toBe(2)
  await expect(note).toHaveValue('Pier 4 is open')
})

test('whoever writes in a plain field keeps the cursor and every letter, and the update comes afterwards', async ({ page }) => {
  const words = 'Pier 4 is still'
  await page.goto('/apps/showcase/echo')
  const note = page.getByLabel('Note', { exact: true })
  await note.click()
  await hearsOfTheUpdateWhileWriting(page, words)
  await painted(page)
  await expect(note).toBeFocused()
  await page.keyboard.type(' open', { delay: 40 })
  await expect(note).toHaveValue(`${words} open`)
  expect(await editions(page)).toBe(1)

  await note.blur()
  await expect.poll(() => editions(page)).toBe(2)
  await expect(note).toHaveValue(`${words} open`)
})
