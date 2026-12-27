import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const pdf = (name: string) => ({ name, mimeType: 'application/pdf', buffer: Buffer.from(name) })
const told = (page: Page) => page.getByRole('main').getByText(/^Told /)

test.beforeEach(async ({ page }) => {
  page.on('filechooser', () => undefined)
  await enter(page)
  await page.goto('/apps/easel/recent')
})

test('an entry of a menu opens the file chooser and hands over what was picked', async ({ page }) => {
  await page.getByRole('button', { name: 'Bring' }).click()
  const chooser = page.waitForEvent('filechooser')
  await page.getByRole('menuitem', { name: 'Combine files' }).click()
  const opened = await chooser
  expect(opened.isMultiple()).toBe(true)
  await opened.setFiles([pdf('a.pdf'), pdf('b.pdf')])
  await expect(told(page)).toHaveText('Told combine: a.pdf, b.pdf')
  await expect(page.locator('input[type="file"]')).toHaveCount(0)
  await expect(page.getByRole('region', { name: 'Combine files' })).toHaveCount(0)

  await page.getByRole('button', { name: 'Bring' }).click()
  await page.getByRole('menuitem', { name: 'Blank sheet' }).click()
  await expect(told(page)).toHaveText('Told blank')
})

test('the main action does it with the keyboard, and says what it does not take', async ({ page }) => {
  await page.getByRole('button', { name: 'New', exact: true }).focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('menuitem', { name: 'Blank sheet' })).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('menuitem', { name: 'Combine files' })).toBeFocused()
  const chooser = page.waitForEvent('filechooser')
  await page.keyboard.press('Enter')
  await (await chooser).setFiles([pdf('a.pdf'), pdf('notes.txt')])
  await expect(told(page)).toHaveText('Told combine: a.pdf')
  const corner = page.getByRole('region', { name: 'Combine files' })
  await expect(corner.locator('[data-slot="upload-row"]')).toHaveCount(1)
  await corner.getByRole('button').click()
  await expect(corner).toHaveCount(0)
})

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 760 } })

  test('the entry does the same in the menu of the bar', async ({ page }) => {
    await page.getByRole('banner').getByRole('button', { name: 'More' }).click()
    await page.getByRole('menuitem', { name: 'Bring' }).click()
    const chooser = page.waitForEvent('filechooser')
    await page.getByRole('menuitem', { name: 'Read a scan' }).click()
    await (await chooser).setFiles([pdf('scan.pdf')])
    await expect(told(page)).toHaveText('Told recognise: scan.pdf')
  })

  test('the round button of the main action does it too', async ({ page }) => {
    await page.getByRole('button', { name: 'New', exact: true }).click()
    const chooser = page.waitForEvent('filechooser')
    await page.getByRole('menuitem', { name: 'Read a scan' }).click()
    await (await chooser).setFiles([pdf('scan.pdf')])
    await expect(told(page)).toHaveText('Told recognise: scan.pdf')
  })
})
