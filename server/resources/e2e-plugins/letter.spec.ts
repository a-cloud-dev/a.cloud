import { expect, test, type Locator, type Page } from '@playwright/test'
import { nextStop } from './keys.ts'
import { enter } from './shell.ts'

const DESK = { width: 1440, height: 900 }
const PHONE = { width: 375, height: 812 }
const KEYBOARD = 300
const SHAPES = ['plain', 'field', 'below']

const letter = (page: Page) => page.getByRole('dialog', { name: 'New letter' })
const text = (page: Page) => letter(page).locator('.ProseMirror')
const tools = (page: Page) => letter(page).getByRole('toolbar', { name: 'Formatting' })
const send = (page: Page) => letter(page).getByRole('button', { name: 'Send', exact: true })
const focused = (page: Page) => page.evaluate(() => document.activeElement?.getAttribute('aria-label') ?? document.activeElement?.textContent)

const boxOf = async (one: Locator) => (await one.boundingBox()) ?? { x: 0, y: 0, width: 0, height: 0 }
const bottomOf = async (one: Locator) => boxOf(one).then(({ y, height }) => y + height)

async function write(page: Page, shape: string, size: { width: number; height: number }) {
  await page.setViewportSize(size)
  await enter(page)
  await page.goto(`/apps/easel/write?shape=${shape}`)
  await page.getByRole('button', { name: 'New letter' }).click()
  await expect(text(page)).toBeVisible()
  await expect(tools(page)).toBeVisible()
}

for (const shape of SHAPES)
  for (const [where, size, height] of [['on the desk', DESK, 560], ['on a phone', PHONE, 812]] as const)
    test(`${shape}: the last row stands at the foot ${where} and the text fills what is left`, async ({ page }) => {
      await write(page, shape, size)
      const window = await boxOf(letter(page))
      expect(window.height).toBe(height)
      const gap = window.y + window.height - (await bottomOf(send(page)))
      expect(gap).toBeLessThanOrEqual(12)
      const bin = await boxOf(letter(page).getByRole('button', { name: 'Discard' }))
      expect(window.x + window.width - bin.x - bin.width).toBeLessThanOrEqual(13)
      const words = await boxOf(text(page))
      expect(words.height).toBeGreaterThan(height * 0.45)
      expect((await boxOf(send(page))).y - words.y - words.height).toBeLessThanOrEqual(shape === 'below' ? 96 : 56)
      await page.mouse.click(words.x + words.width / 2, words.y + words.height - 6)
      await page.keyboard.type('Dear Lea')
      await expect(text(page)).toHaveText('Dear Lea')
      expect(window.y + window.height - (await bottomOf(send(page)))).toBe(gap)
    })

test('the foot and the tools stay while two hundred lines scroll', async ({ page }) => {
  await write(page, 'long', DESK)
  const [foot, bar] = [await boxOf(send(page)), await boxOf(tools(page))]
  await text(page).getByText('Line 200').scrollIntoViewIfNeeded()
  await expect(text(page).getByText('Line 200')).toBeInViewport()
  expect(await boxOf(send(page))).toEqual(foot)
  const now = await boxOf(tools(page))
  expect(now.y).toBeLessThanOrEqual(bar.y)
  expect(now.y).toBeGreaterThanOrEqual((await boxOf(letter(page))).y)
  await send(page).click()
  await expect(letter(page).getByText('Sent')).toBeAttached()
  expect(await boxOf(send(page))).toEqual(foot)
})

for (const shape of ['plain', 'field', 'below'])
  test(`${shape}: the tools are one row, and what finds no room is behind one button`, async ({ page }) => {
    await write(page, shape, DESK)
    expect((await boxOf(tools(page))).height).toBeLessThanOrEqual(41)
    const more = tools(page).getByRole('button', { name: 'More actions' })
    await letter(page).getByRole('button', { name: 'Make large' }).click()
    await expect(more).toHaveCount(0)
    await letter(page).getByRole('button', { name: 'Make smaller' }).click()
    if (shape === 'field') return
    await expect(more).toBeVisible()
    await text(page).click()
    await page.keyboard.type('First')
    await more.click()
    await page.getByRole('menu').getByText('Task list', { exact: true }).click()
    await expect(text(page).locator('[data-checked], input[type="checkbox"], [data-check], li')).not.toHaveCount(0)
  })

test('Tab goes from the subject into the text and on to send, shift and tab to the tools, one stop with arrows inside', async ({ page }) => {
  await write(page, 'plain', DESK)
  await letter(page).getByRole('textbox', { name: 'To' }).focus()
  await page.keyboard.press('Tab')
  expect(await letter(page).getByRole('textbox', { name: 'Subject' }).evaluate((one) => one === document.activeElement)).toBe(true)
  await page.keyboard.press('Tab')
  await expect(text(page)).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(send(page)).toBeFocused()
  await page.keyboard.press('Shift+Tab')
  const first = await focused(page)
  expect(await tools(page).evaluate((one) => one.contains(document.activeElement))).toBe(true)
  await page.keyboard.press('ArrowRight')
  expect(await tools(page).evaluate((one) => one.contains(document.activeElement))).toBe(true)
  expect(await focused(page)).not.toBe(first)
  await nextStop(page)
  await expect(send(page)).toBeFocused()
})

test('on a phone the tools are closed behind one button', async ({ page }) => {
  await write(page, 'plain', PHONE)
  await expect(tools(page).getByRole('button')).toHaveCount(1)
  const closed = await boxOf(tools(page))
  await tools(page).getByRole('button', { name: 'Formatting' }).click()
  await expect(tools(page).getByRole('button', { name: 'Bold' })).toBeVisible()
  expect((await boxOf(tools(page))).height).toBe(closed.height)
  expect(await tools(page).evaluate((one) => one.scrollWidth - one.clientWidth)).toBeLessThanOrEqual(0)
  await tools(page).getByRole('button', { name: 'Formatting' }).click()
  await expect(tools(page).getByRole('button')).toHaveCount(1)
})

test('on a phone the foot stays above the keyboard', async ({ page }) => {
  await page.addInitScript(() => {
    const seen = Object.assign(new EventTarget(), { width: 375, height: 812, scale: 1, offsetTop: 0, offsetLeft: 0, pageTop: 0, pageLeft: 0 })
    Object.defineProperty(window, 'visualViewport', { value: seen, configurable: true })
    addEventListener('keyboard', (event) => {
      if (event instanceof CustomEvent) Object.assign(seen, event.detail)
      seen.dispatchEvent(new Event('resize'))
    })
  })
  await write(page, 'plain', PHONE)
  const covers = (height: number, offsetTop: number) => page.evaluate((detail) => window.dispatchEvent(new CustomEvent('keyboard', { detail })), { height, offsetTop })
  await covers(PHONE.height - KEYBOARD, 0)
  await expect.poll(() => bottomOf(letter(page))).toBe(PHONE.height - KEYBOARD)
  expect(await bottomOf(send(page))).toBeLessThanOrEqual(PHONE.height - KEYBOARD)
  await covers(PHONE.height - KEYBOARD, 40)
  await expect.poll(async () => (await boxOf(letter(page))).y).toBe(40)
  await covers(PHONE.height, 0)
  await expect.poll(() => bottomOf(letter(page))).toBe(PHONE.height)
})

for (const size of [DESK, PHONE])
  test(`the paper clip is as high as its neighbours and names itself, on ${size.width} pixels`, async ({ page }) => {
    await write(page, 'plain', size)
    const clip = letter(page).getByRole('button', { name: 'Attach files' })
    const [one, next] = [await boxOf(clip), await boxOf(send(page))]
    expect([one.y, one.height]).toEqual([next.y, next.height])
    if (size === DESK) {
      await clip.hover()
      await expect(page.getByRole('tooltip', { name: 'Attach files' })).toBeVisible()
    }
    const choosing = page.waitForEvent('filechooser')
    await clip.click()
    await (await choosing).setFiles({ name: 'plan.txt', mimeType: 'text/plain', buffer: Buffer.from('plan') })
    const row = letter(page).locator('[data-slot="upload-row"]')
    await expect(row).toContainText('plan.txt')
    expect(await bottomOf(row)).toBeLessThanOrEqual(next.y)
    expect(await boxOf(send(page))).toEqual(next)
  })
