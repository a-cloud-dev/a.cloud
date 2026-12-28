import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const PIXEL = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='

type Pasted = { name?: string; type?: string; words?: string }

const start = async (page: Page, address = 'report') => {
  await page.setViewportSize({ width: 1200, height: 740 })
  await enter(page)
  await page.goto(`/apps/easel/${address}`)
  await expect(page.getByRole('textbox', { name: 'Notes', exact: true })).toBeVisible()
}

const paste = (page: Page, what: Pasted = {}) =>
  page.evaluate(
    ({ name = 'image.png', type = 'image/png', words, bytes }) => {
      const clipboardData = new DataTransfer()
      clipboardData.items.add(new File([Uint8Array.from(atob(bytes), (sign) => sign.charCodeAt(0))], name, { type }))
      if (words !== undefined) clipboardData.setData('text/plain', words)
      const event = new ClipboardEvent('paste', { bubbles: true, cancelable: true })
      Object.defineProperty(event, 'clipboardData', { value: clipboardData })
      document.activeElement?.dispatchEvent(event)
      return event.defaultPrevented
    },
    { ...what, bytes: PIXEL },
  )

const told = (page: Page) => page.getByText(/^Told:/)

test('a picture from the clipboard goes to the one part it belongs to', async ({ page }) => {
  await start(page)
  await paste(page)
  await expect(told(page)).toHaveText('Told: area image.png')
  await page.getByRole('textbox', { name: 'Search the faults' }).focus()
  await paste(page, { name: 'second.png' })
  await expect(told(page)).toHaveText('Told: area image.png | area second.png')
  await page.getByRole('textbox', { name: 'Notes', exact: true }).click()
  await paste(page, { name: 'third.png' })
  await expect(told(page)).toHaveText('Told: area image.png | area second.png | text third.png')
  await expect(page.getByRole('textbox', { name: 'Notes', exact: true }).locator('img:not([class^=ProseMirror])')).toHaveCount(1)
})

test('in a dialog a pasted picture goes to the field there', async ({ page }) => {
  await start(page)
  await page.getByRole('button', { name: 'Report a fault' }).click()
  await page.getByRole('dialog').getByRole('textbox', { name: 'What is wrong' }).focus()
  await paste(page)
  await expect(told(page)).toHaveText('Told: field image.png')
  await expect(page.getByRole('group', { name: 'Pictures' }).getByText('image.png')).toBeVisible()
})

test('a dialog without a place for files keeps a paste from the page behind', async ({ page }) => {
  await start(page, 'report?bare')
  await page.getByRole('button', { name: 'Report a fault' }).click()
  await page.getByRole('dialog').getByRole('textbox', { name: 'What is wrong' }).focus()
  expect(await paste(page)).toBe(false)
  await expect(told(page)).toHaveText('Told:')
})

test('words that come with a picture are pasted as words into a field, and a file that is not wanted is refused', async ({ page }) => {
  await start(page)
  await page.getByRole('textbox', { name: 'Search the faults' }).focus()
  expect(await paste(page, { words: 'Cells of a sheet' })).toBe(false)
  await expect(told(page)).toHaveText('Told:')
  expect(await paste(page, { name: 'plan.pdf', type: 'application/pdf', words: 'plan.pdf' })).toBe(true)
  await expect(page.getByRole('region', { name: 'Bring files' })).toContainText('plan.pdf')
  await expect(told(page)).toHaveText('Told:')
})

test('attached files as rows are as wide as the fields of their form', async ({ page }) => {
  await start(page)
  await page.getByRole('button', { name: 'Report a fault' }).click()
  const [list, form] = await Promise.all([page.getByRole('list', { name: 'Attached so far' }).boundingBox(), page.getByRole('form', { name: 'Fault' }).boundingBox()])
  expect(list?.width).toBe(form?.width)
})
