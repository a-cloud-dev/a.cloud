import { expect, test, type Locator, type Page } from '@playwright/test'
import { nextStop } from './keys.ts'
import { enter } from './shell.ts'

const PHONE = { width: 390, height: 780 }

const start = async (page: Page, shape: string) => {
  await enter(page)
  await page.goto(`/apps/easel/register?shape=${shape}`)
}

const boxOf = async (one: Locator) => (await one.boundingBox()) ?? { x: 0, y: 0, width: 0, height: 0 }

const overlap = async (one: Locator, other: Locator) => {
  const [a, b] = [await boxOf(one), await boxOf(other)]
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

const underlined = (one: Locator) => one.evaluate((element) => getComputedStyle(element).textDecorationLine)

test('a column that takes the room with less keeps the last one in view, and the wide one its width', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await start(page, 'table')
  const head = (name: string) => page.getByRole('columnheader', { name })
  await expect(head('Labels')).toBeVisible()
  expect((await boxOf(head('Name'))).width).toBeGreaterThanOrEqual(256)
  expect((await boxOf(head('Mail'))).width).toBeGreaterThanOrEqual(160)
  await page.setViewportSize({ width: 1840, height: 900 })
  await expect.poll(async () => Math.round((await boxOf(head('Name'))).width - (await boxOf(head('Mail'))).width)).toBe(96)
})

test('a link in a cell is underlined under the pointer and with the keyboard only', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await start(page, 'table')
  const link = page.getByRole('link', { name: 'person1@harbour.example' })
  expect(await underlined(link)).toBe('none')
  expect(await link.evaluate((element) => [element.firstElementChild ?? element].map((words) => words.scrollWidth > words.clientWidth && getComputedStyle(words).textOverflow === 'ellipsis'))).toEqual([true])
  await link.hover()
  expect(await underlined(link)).toBe('underline')
  await page.mouse.move(0, 0)
  await page.getByRole('link', { name: 'Lea Nordmann 2', exact: true }).focus()
  await nextStop(page)
  await expect(link).toBeFocused()
  expect(await underlined(link)).toBe('underline')
})

for (const shape of ['table', 'headed'])
  test(`the pages of a table stay clear of the round action, ${shape}`, async ({ page }) => {
    await page.setViewportSize(PHONE)
    await start(page, shape)
    const round = page.locator('[data-slot="round-action"]')
    const next = page.getByRole('button', { name: 'Next page' })
    await expect(round).toBeVisible()
    await expect(next).toBeVisible()
    expect(await overlap(round, next)).toBe(false)
    await next.scrollIntoViewIfNeeded()
    await next.click()
    await expect(page.locator('[data-slot="paging"]')).toContainText('41')
    expect(await overlap(round, next)).toBe(false)
  })

test('the last row of a list can be scrolled clear of the round action', async ({ page }) => {
  await page.setViewportSize(PHONE)
  await start(page, 'list')
  const last = page.getByRole('list', { name: 'People' }).getByRole('listitem').last()
  await last.waitFor()
  await last.evaluate((element) => {
    for (let around = element.parentElement; around; around = around.parentElement) around.scrollTop = around.scrollHeight
  })
  expect(await overlap(page.locator('[data-slot="round-action"]'), last)).toBe(false)
})
