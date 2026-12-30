import { expect, test, type Page } from '@playwright/test'
import { timePasses } from '../e2e/support/moments.ts'
import { enter, requestLog } from './shell.ts'

test.beforeEach(async ({ page }) => {
  await enter(page)
})

const editor = (page: Page) => page.locator('.ProseMirror')

async function draft(page: Page): Promise<void> {
  await page.goto('/apps/showcase/draft')
  await expect(editor(page)).toHaveAttribute('contenteditable', 'true')
}

const slow = (page: Page, how: string) => page.request.post(`/__mock/rooms/slow?${how}`)

async function write(page: Page, words: string): Promise<void> {
  await editor(page).click()
  await page.keyboard.type(words, { delay: 30 })
}

const toBoard = (page: Page) => page.getByRole('link', { name: 'Board', exact: true }).first().click()

const board = (page: Page) => expect(page.getByRole('heading', { level: 1, name: 'Board' })).toBeVisible()

const LONGER_THAN_SAVING_WAITS_MS = 10_000

const saves = async (page: Page) => (await requestLog(page)).filter((line) => line === 'POST /apps/showcase/draft').length

test('words typed right before leaving are in the text, and the app hears them once', async ({ page }) => {
  await page.clock.install()
  await draft(page)
  await slow(page, 'line=700')
  await write(page, 'Pier 4 opens at noon')
  await toBoard(page)
  await board(page)
  await slow(page, '')

  await draft(page)
  await expect(editor(page)).toContainText('Pier 4 opens at noon')
  await expect(page.getByText('Kept 1 times: "text":"Pier 4 opens at noon"')).toBeVisible()
  await timePasses(page, LONGER_THAN_SAVING_WAITS_MS)
  await toBoard(page)
  await board(page)
  expect(await saves(page)).toBe(1)
})

test('words typed right before a reload are in the text', async ({ page }) => {
  await draft(page)
  await slow(page, 'line=700')
  await write(page, 'Pier 4 opens at noon')
  page.on('dialog', (dialog) => void dialog.accept())
  await page.reload()

  await expect(editor(page)).toContainText('Pier 4 opens at noon')
  await expect(page.getByText(/^Kept \d times: "text":"Pier 4 opens at noon"/)).toBeVisible()
})

test('words typed right before the tab closes are in the text', async ({ page, context }) => {
  await draft(page)
  await slow(page, 'line=700')
  await write(page, 'Pier 4 opens at noon')
  const closed = page.waitForEvent('close')
  page.on('dialog', (dialog) => void dialog.accept())
  await page.close({ runBeforeUnload: true })
  await closed

  const next = await context.newPage()
  await draft(next)
  await expect(editor(next)).toContainText('Pier 4 opens at noon')
})

test('storing now answers with the last letter although its echo is still out', async ({ page }) => {
  await draft(page)
  await slow(page, 'line=400&echo=1500')
  await write(page, 'Pier 4')
  await page.getByRole('button', { name: 'Publish' }).click()

  await expect(page.getByText('Published "text":"Pier 4"')).toBeVisible()
  const { version, stored }: { version: number; stored: number } = await (await page.request.get('/__mock/rooms/stored')).json()
  expect(stored).toBe(version)
})

test('storing now says when there is no connection', async ({ page, context }) => {
  await draft(page)
  await context.setOffline(true)
  await write(page, 'Pier 4')
  await page.getByRole('button', { name: 'Publish' }).click()

  await expect(page.getByText('Published not stored')).toBeVisible({ timeout: 15_000 })
})

const question = (page: Page) => page.getByRole('dialog', { name: 'Leave and discard what was written?' })
const field = (page: Page) => page.getByLabel('Your answer')

async function answer(page: Page): Promise<void> {
  await page.goto('/apps/showcase/answer')
  await field(page).fill('Yes, at eight')
}

test('a page with something unsaved asks before a link', async ({ page }) => {
  await answer(page)
  await toBoard(page)
  await expect(question(page)).toBeVisible()
  await question(page).getByRole('button', { name: 'Cancel' }).click()
  await expect(field(page)).toHaveValue('Yes, at eight')

  await toBoard(page)
  await question(page).getByRole('button', { name: 'Leave' }).click()
  await board(page)
})

test('a page with something unsaved asks before the way back and the way forward', async ({ page }) => {
  await page.goto('/apps/showcase/answer')
  await toBoard(page)
  await board(page)
  await page.getByRole('link', { name: 'First note' }).first().click()
  await expect(page.getByLabel('Title')).toBeVisible()
  await page.evaluate(() => history.go(-2))
  await expect(field(page)).toBeVisible()
  await field(page).fill('Yes, at eight')

  await page.evaluate(() => history.go(2))
  await expect(question(page)).toBeVisible()
  await expect(page).toHaveURL(/\/answer$/)
  await question(page).getByRole('button', { name: 'Cancel' }).click()
  await expect(field(page)).toHaveValue('Yes, at eight')

  await page.evaluate(() => history.go(2))
  await question(page).getByRole('button', { name: 'Leave' }).click()
  await expect(page).toHaveURL(/\/showcase\/1$/)
  await expect(page.getByLabel('Title')).toBeVisible()
})

test('back asks, and goes back only when told', async ({ page }) => {
  await draft(page)
  await page.getByRole('link', { name: 'To the answer' }).click()
  await field(page).fill('Yes, at eight')
  await page.evaluate(() => history.back())
  await expect(question(page)).toBeVisible()
  await expect(page).toHaveURL(/\/answer$/)
  await question(page).getByRole('button', { name: 'Cancel' }).click()
  await expect(field(page)).toHaveValue('Yes, at eight')

  await page.evaluate(() => history.back())
  await question(page).getByRole('button', { name: 'Leave' }).click()
  await expect(page).toHaveURL(/\/draft$/)
  await expect(editor(page)).toBeVisible()
})

for (const way of ['reload', 'close'] as const)
  test(`a page with something unsaved asks before ${way}`, async ({ page }) => {
    await page.goto('/apps/showcase/answer')
    await field(page).click()
    await page.keyboard.type('Yes, at eight')
    const asked = page.waitForEvent('dialog')
    const gone = way === 'close' ? page.close({ runBeforeUnload: true }) : page.evaluate(() => location.reload())
    const dialog = await asked
    expect(dialog.type()).toBe('beforeunload')
    await dialog.dismiss()
    await gone
    await expect(field(page)).toHaveValue('Yes, at eight')
  })

test('nothing asks when the answer was sent', async ({ page }) => {
  await page.goto('/apps/showcase/answer')
  await field(page).fill('Yes, at eight')
  await page.getByRole('button', { name: 'Send' }).click()
  await expect(page.getByText('Sent Yes, at eight')).toBeVisible()
  await expect(field(page)).toHaveValue('')
  await toBoard(page)
  await board(page)
})
