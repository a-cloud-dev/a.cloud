import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const INBOX = '/apps/showcase/inbox'
const PHONE = { width: 375, height: 740 }

const field = (page: Page) => page.getByRole('banner').getByRole('combobox', { name: 'Search letters' })
const letters = (page: Page) => page.getByRole('main').getByRole('listitem')

test('the bar searches in the app, and the address keeps the words', async ({ page }) => {
  await enter(page)
  await page.goto(INBOX)
  await expect(letters(page)).toHaveCount(30)
  await expect(page.getByRole('search')).toHaveCount(1)
  await expect(page.getByRole('button', { name: 'Search everywhere' })).toHaveCount(0)

  await field(page).fill('tide')
  await expect(page.getByText('Heard tide')).toBeVisible()
  await field(page).press('Enter')
  await expect(page).toHaveURL(/\/inbox\?q=tide$/)
  await expect(letters(page)).toHaveCount(6)

  await field(page).fill('pier')
  await field(page).press('Enter')
  await expect(page).toHaveURL(/q=pier$/)
  await page.goBack()
  await expect(field(page)).toHaveValue('tide')
  await page.reload()
  await expect(field(page)).toHaveValue('tide')
  await page.getByRole('button', { name: 'Clear search' }).click()
  await expect(letters(page)).toHaveCount(30)
  await expect(field(page)).toHaveValue('')
})

test('keys lead into the field, and everything else stays one step away', async ({ page }) => {
  await enter(page)
  await page.goto(INBOX)
  await expect(letters(page)).toHaveCount(30)
  await page.keyboard.press('/')
  await expect(field(page)).toBeFocused()
  await expect(field(page)).toHaveValue('')
  await field(page).blur()
  await page.keyboard.press('ControlOrMeta+k')
  await expect(field(page)).toBeFocused()

  await page.keyboard.type('write')
  await expect(page.getByRole('option')).toHaveText([/Write a letter/, /Search everywhere for “write”/])
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog', { name: 'New letter' })).toBeVisible()
  await page.getByRole('dialog', { name: 'New letter' }).getByRole('button', { name: 'Close' }).click()

  await page.getByRole('button', { name: 'Filter letters' }).click()
  await expect(page.getByRole('dialog', { name: 'Filter letters' })).toBeVisible()
  await page.keyboard.press('Escape')

  await field(page).focus()
  await page.keyboard.press('ControlOrMeta+k')
  await expect(page.getByRole('dialog').getByRole('combobox')).toBeFocused()
  await page.keyboard.press('Escape')
  await field(page).fill('tide')
  const everywhere = page.waitForRequest(/\/search\/results\?q=tide/)
  await page.keyboard.press('Shift+Enter')
  await everywhere
})

test('on a phone the search icon opens the field across the bar', async ({ page }) => {
  await page.setViewportSize(PHONE)
  await enter(page)
  await page.goto(INBOX)
  await expect(letters(page)).toHaveCount(30)
  await expect(field(page)).toBeHidden()
  await page.getByRole('banner').getByRole('button', { name: 'Search', exact: true }).click()
  await expect(field(page)).toBeFocused()
  await field(page).fill('tide')
  await field(page).press('Enter')
  await expect(letters(page)).toHaveCount(6)
  await expect(field(page)).toHaveValue('tide')
  await expect(field(page)).not.toBeFocused()
  await page.getByRole('banner').getByRole('button', { name: 'Back' }).click()
  await expect(field(page)).toBeHidden()
})

test('on a phone the main action is a round button that leaves the last row free', async ({ page }) => {
  await page.setViewportSize(PHONE)
  await enter(page)
  await page.goto(INBOX)
  const round = page.getByRole('button', { name: 'Write a letter' })
  await expect(round).toBeVisible()
  await expect(page.getByRole('banner').getByRole('button', { name: 'New' })).toHaveCount(0)

  const last = letters(page).last()
  await last.scrollIntoViewIfNeeded()
  await page.mouse.move(180, 400)
  await page.mouse.wheel(0, 5000)
  await expect(async () => {
    const [row, button] = [await last.boundingBox(), await round.boundingBox()]
    expect((row?.y ?? 0) + (row?.height ?? 0)).toBeLessThanOrEqual(button?.y ?? 0)
  }).toPass()

  await page.getByRole('banner').getByRole('button', { name: 'Search', exact: true }).click()
  await expect(round).toHaveCount(0)
  await page.getByRole('banner').getByRole('button', { name: 'Back' }).click()
  await round.click()
  await expect(page.getByRole('dialog', { name: 'New letter' })).toBeVisible()
})

test('on a phone the round button of Files opens its menu', async ({ page }) => {
  await page.setViewportSize(PHONE)
  await enter(page)
  const round = page.getByRole('button', { name: 'New', exact: true })
  await round.click()
  await page.getByRole('menuitem', { name: 'New folder' }).click()
  await expect(page.getByRole('textbox', { name: 'Name' })).toBeFocused()
  await expect(round).toHaveCount(0)
})

test('on a wide screen the main action stays above the side bar', async ({ page }) => {
  await enter(page)
  await page.goto(INBOX)
  await expect(page.getByRole('button', { name: 'Write a letter' })).toHaveCount(1)
  await expect(page.locator('[data-slot="round-action"]')).toHaveCount(0)
})

test('the head of a letter is one line each, close together', async ({ page }) => {
  await page.setViewportSize(PHONE)
  await enter(page)
  await page.goto(INBOX)
  await page.getByRole('button', { name: 'Write a letter' }).click()
  const [to, subject] = [page.locator('[data-line]').nth(0), page.locator('[data-line]').nth(1)]
  await expect(page.getByLabel('Subject')).toBeVisible()
  const [upper, lower] = [await to.boundingBox(), await subject.boundingBox()]
  expect((upper?.y ?? 0) + (upper?.height ?? 0)).toBeCloseTo(lower?.y ?? 0, 0)
  expect(lower?.height).toBeLessThan(48)
  await page.getByLabel('To', { exact: true }).fill('lea@example.org,')
  await expect(page.getByRole('dialog').getByText('lea@example.org').first()).toBeVisible()
})
