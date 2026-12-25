import { expect, test, type Page } from '@playwright/test'
import { DOCUMENT_BYTES } from '@a-cloud/ui/protocol'
import { enter } from './shell.ts'

test.beforeEach(({ page }) => enter(page))

const FRAME = 400
const SAVED_FRAME = JSON.stringify({ type: 'doc', content: [{ type: 'paragraph', attrs: { id: 'n_123456789012', styleId: null, align: null, indent: null, spacing: null, list: null }, content: [{ type: 'text', text: '' }] }] }).length
const text = (page: Page) => page.getByRole('textbox', { name: 'Text' })
const length = (page: Page) => text(page).evaluate((one) => (one.textContent ?? '').length)
const notice = (page: Page) => page.getByRole('main').getByRole('status')
const saved = async (page: Page, characters: number) => {
  const state = page.getByText(/^Saved \d+$/)
  await expect.poll(async () => ((await state.count()) > 0 ? Number((await state.innerText()).slice(6)) : 0)).toBeGreaterThanOrEqual(characters)
}
const open = async (page: Page, characters: number) => {
  await page.goto(`/apps/showcase/long/${characters}`)
  await expect(text(page)).toBeVisible()
}

const paste = (page: Page, characters: number) =>
  text(page).evaluate((one, count) => {
    const clipboardData = new DataTransfer()
    clipboardData.setData('text/plain', 'y'.repeat(count))
    const event = new ClipboardEvent('paste', { bubbles: true, cancelable: true })
    Object.defineProperty(event, 'clipboardData', { value: clipboardData })
    one.dispatchEvent(event)
  }, characters)

test('a text of 200,001 characters opens, is written on, saved and opened again', async ({ page }) => {
  await open(page, 200_001)
  await expect(notice(page)).toHaveText('')
  await text(page).press('End')
  await page.keyboard.type('end')
  await saved(page, SAVED_FRAME + 200_004)
  await page.reload()
  await expect.poll(() => length(page)).toBe(200_004)
})

test('just below the limit the text says so, takes typing and refuses a paste that does not fit', async ({ page }) => {
  const characters = DOCUMENT_BYTES - FRAME
  await open(page, characters)
  await expect(notice(page)).toContainText('almost full')
  await text(page).press('End')
  await page.keyboard.type('end')

  await paste(page, 5000)
  await expect(page.getByText('That does not fit in this text.')).toBeVisible()
  expect(await length(page)).toBe(characters + 3)
  await page.keyboard.type('!')
  await expect.poll(() => length(page)).toBe(characters + 4)
  await saved(page, SAVED_FRAME + characters + 4)
  await page.reload()
  await expect.poll(() => length(page)).toBe(characters + 4)
})

test('a text far above the limit opens, says how much is too much, and is saved once it is shorter', async ({ page }) => {
  await open(page, 900_000)
  await expect(notice(page)).toContainText(/66\d,\d{3} characters too long/)
  expect(await length(page)).toBe(900_000)
  await text(page).press('ControlOrMeta+a')
  await paste(page, 1000)
  await expect(notice(page)).toHaveText('')
  await saved(page, 1000)
  await page.reload()
  await expect.poll(() => length(page)).toBe(1000)
})
