import { expect, test, type Locator, type Page } from '@playwright/test'
import { stopBefore } from './keys.ts'
import { enter } from './shell.ts'

const PHONE = { width: 375, height: 740 }

const boxOf = async (part: Locator) => {
  const box = await part.boundingBox()
  if (!box) throw new Error('it has no box')
  return box
}

const start = async (page: Page, address: string, size = PHONE) => {
  await page.setViewportSize(size)
  await enter(page)
  await page.goto(`/apps/easel/${address}`)
}

test('on a phone the round button goes and comes with a list that scrolls in a frame of its own', async ({ page }) => {
  await start(page, 'outbox')
  const round = page.locator('[data-slot="round-action"]')
  const list = page.frameLocator('iframe[title="Messages"]').locator('[data-list]')
  const scroll = (by: number) =>
    list.evaluate((element, top) => {
      element.scrollBy({ top, behavior: 'instant' })
      return new Promise((drawn) => requestAnimationFrame(() => requestAnimationFrame(drawn)))
    }, by)
  await expect(list).toBeVisible()
  await expect(round).toHaveCSS('opacity', '1')
  await scroll(300)
  await scroll(100)
  await expect(round).toHaveCSS('opacity', '0')
  await scroll(-20)
  await expect(round).toHaveCSS('opacity', '1')
  await scroll(100)
  await expect(round).toHaveCSS('opacity', '0')
  await scroll(99_999)
  await expect(round).toHaveCSS('opacity', '1')
})

test('on a phone a toast stands above the round button', async ({ page }) => {
  await start(page, 'outbox')
  const round = page.locator('[data-slot="round-action"]')
  await round.click()
  const toast = page.locator('[data-sonner-toast]')
  await expect(toast.getByRole('button', { name: 'Undo' })).toBeVisible()
  await expect.poll(async () => { const { y, height } = await boxOf(toast); return y + height }).toBeLessThanOrEqual((await boxOf(round)).y)
})

test('the way back says how much is unread in an app without a strip', async ({ page }) => {
  await start(page, 'outbox/opened')
  await expect(page.getByRole('button', { name: 'Back to Inbox, 7' })).toBeVisible()
})

test('the buttons of a row that stays are 44 pixels for a finger', async ({ browser }) => {
  const page = await browser.newPage({ viewport: PHONE, hasTouch: true })
  await start(page, 'long-letter')
  for (const name of ['Do archive', 'Do trash']) {
    const { width, height } = await boxOf(page.getByRole('button', { name }))
    expect([width, height]).toEqual([44, 44])
  }
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(375)
  await page.close()
})

test('in a writing window tab goes from field to field and to send, and shift and tab reach what lies between', async ({ page }) => {
  await start(page, 'write?shape=mail', { width: 1440, height: 900 })
  await page.getByRole('button', { name: 'New letter' }).click()
  const letter = page.getByRole('dialog', { name: 'New mail' })
  await expect(letter.getByRole('toolbar', { name: 'Formatting' })).toBeVisible()
  await letter.getByRole('combobox', { name: 'To' }).click()
  await page.keyboard.press('Tab')
  await expect(letter.getByRole('textbox', { name: 'Subject' })).toBeFocused()
  await page.keyboard.type('Keys')
  await stopBefore(page)
  await expect(letter.getByRole('button', { name: 'Bcc' })).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(letter.getByRole('textbox', { name: 'Subject' })).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(letter.locator('.ProseMirror')).toBeFocused()
  await page.keyboard.type('They hang in the office.')
  await page.keyboard.press('Tab')
  await expect(letter.getByRole('button', { name: 'Send', exact: true })).toBeFocused()
  await page.keyboard.press('Shift+Tab')
  await expect(letter.locator('.ProseMirror')).not.toBeFocused()
  await expect(letter.locator('.ProseMirror')).toContainText('They hang in the office.')
})
