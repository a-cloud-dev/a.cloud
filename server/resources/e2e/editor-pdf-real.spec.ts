import { readFileSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { putFile, rootFolderId, signIn, unique } from './helpers'

const FIXTURE = 'tests/fixtures/pdf/form.pdf'
const SHOTS = 'tests/screenshots/editor/pdf'

async function upload(page: Page): Promise<number> {
  await signIn(page)
  const root = await rootFolderId(page)
  const name = `${unique('formular')}.pdf`
  await putFile(page, root, name, readFileSync(FIXTURE), 'application/pdf')
  const listing = await page.request.get(`/files/folders/${root}/children`, { headers: { Accept: 'application/json' } })
  const body: { entries: { id: number; name: string }[] } = await listing.json()
  const found = body.entries.find((entry) => entry.name === name)
  if (!found) throw new Error('uploaded file not listed')
  return found.id
}

async function stored(page: Page, id: number): Promise<string> {
  const response = await page.request.get(`/files/${id}/content`)
  expect(response.ok()).toBe(true)
  return (await response.body()).toString('latin1')
}

async function open(page: Page, id: number): Promise<void> {
  await page.goto(`/office/${id}?core=1`)
  await expect(page.getByTestId('engine-editor')).toBeVisible({ timeout: 90_000 })
  await expect(page.getByTestId('pdf-rail')).toBeVisible()
  await expect(page.getByTestId('engine-page').first()).toBeVisible()
}

async function tab(page: Page, name: string): Promise<void> {
  await page.getByRole('tab', { name }).click()
}

test.describe('english', () => {
  test('a pdf opens through /office/{id}?core=1, takes a highlight, a note and a form field, saves through PUT /office/{id}/bytes and shows all of it after a reload', async ({ page }) => {
    const id = await upload(page)
    await open(page, id)
    await expect(page.getByTestId('engine-status-page')).toHaveText('Page 1 of 1')
    await expect(page.getByTestId('pdf-thumb-0')).toBeVisible()

    await page.getByRole('button', { name: 'Find', exact: true }).click()
    await page.getByRole('searchbox').fill('Secret')
    await expect(page.getByTestId('pdf-find-count')).toHaveText('Match 1 of 1')
    const hit = page.getByTestId('pdf-match-current')
    await expect(hit).toBeVisible()
    const box = await hit.boundingBox()
    if (!box) throw new Error('no match box')
    await page.mouse.dblclick(box.x + 6, box.y + box.height / 2)
    await expect(page.getByTestId('engine-selection').first()).toBeVisible()
    await tab(page, 'Comment')
    await page.getByRole('button', { name: 'Highlight' }).click()
    await expect(page.locator('[data-testid="pdf-annotation"][data-subtype="Highlight"]')).toHaveCount(1)

    await page.getByRole('button', { name: 'Sticky Note' }).click()
    await expect(page.getByTestId('pdf-tool-hint')).toBeVisible()
    const content = (await page.getByTestId('engine-content').boundingBox()) ?? (() => { throw new Error('no content') })()
    await page.mouse.click(content.x + 420, content.y + 140)
    const dialog = page.getByRole('dialog')
    await dialog.getByRole('textbox', { name: 'Text' }).fill('Please check')
    await dialog.getByRole('button', { name: 'OK' }).click()
    await expect(page.locator('[data-testid="pdf-annotation"][data-subtype="Text"]')).toHaveCount(1)

    const field = page.getByRole('textbox', { name: 'name', exact: true })
    const agree = page.getByRole('checkbox', { name: 'agree', exact: true })
    await field.fill('Anna Müller')
    await field.press('Enter')
    await agree.click()
    await expect(field).toHaveValue('Anna Müller')
    await expect(agree).toBeChecked()

    await page.getByRole('button', { name: 'Back to Files' }).click()
    await expect(page).toHaveURL((url) => url.pathname === '/files' || url.pathname.startsWith('/files/folders/'))
    await expect.poll(async () => stored(page, id), { timeout: 30_000 }).toContain('/Highlight')
    await expect.poll(async () => stored(page, id)).toContain('Please check')

    await open(page, id)
    await expect(page.locator('[data-testid="pdf-annotation"][data-subtype="Highlight"]')).toHaveCount(1)
    await expect(page.locator('[data-testid="pdf-annotation"][data-subtype="Text"]')).toHaveCount(1)
    await expect(field).toHaveValue('Anna Müller')
    await expect(agree).toBeChecked()
  })

  test('pages are rotated, inserted and deleted from the rail and the status bar follows', async ({ page }) => {
    const id = await upload(page)
    await open(page, id)
    await tab(page, 'Pages')
    await page.getByRole('button', { name: 'Insert Blank Page' }).click()
    await expect(page.getByTestId('engine-status-page')).toHaveText('Page 1 of 2')
    await expect(page.getByTestId('pdf-thumb-1')).toBeVisible()
    await page.getByTestId('pdf-thumb-1').click()
    await page.getByTestId('pdf-rail').getByRole('button', { name: 'Delete page' }).click()
    const deletion = page.getByRole('dialog', { name: 'Delete selected pages?' })
    await expect(deletion).toContainText('Pages to delete: 2.')
    await deletion.getByRole('button', { name: 'Cancel' }).click()
    await expect(page.getByTestId('pdf-thumb-1')).toBeVisible()
    await page.getByTestId('pdf-rail').getByRole('button', { name: 'Delete page' }).click()
    await deletion.getByRole('button', { name: 'Delete page' }).click()
    await expect(page.getByTestId('engine-status-page')).toHaveText('Page 1 of 1')
  })

  test('crop previews without changing the PDF, then applies and resets the view without removing text', async ({ page }) => {
    const id = await upload(page)
    await open(page, id)
    const canvas = page.getByTestId('engine-page').first()
    const original = await canvas.evaluate((el) => el.getBoundingClientRect().width)
    const trigger = page.getByTestId('pdf-rail').getByRole('button', { name: 'Crop pages' })
    await trigger.click()
    const crop = page.getByTestId('pdf-rail').getByRole('form', { name: 'Crop pages' })
    await expect(crop.getByRole('heading', { name: 'Crop pages' })).toBeFocused()
    await expect(page.getByRole('dialog', { name: 'Crop pages' })).toHaveCount(0)
    await expect(crop).toContainText('It does not remove that content from the PDF.')
    await crop.getByRole('spinbutton', { name: 'Left (pt)' }).fill('100')
    await expect.poll(() => canvas.evaluate((el) => el.getBoundingClientRect().width)).toBe(original)
    await crop.getByRole('spinbutton', { name: 'Left (pt)' }).press('Escape')
    await expect(crop).not.toBeVisible()
    await expect(trigger).toBeFocused()
    await trigger.press('Enter')
    await crop.getByRole('spinbutton', { name: 'Left (pt)' }).fill('100')
    await crop.getByRole('button', { name: 'Apply crop' }).click()
    await expect(crop).not.toBeVisible()
    await expect.poll(() => canvas.evaluate((el) => el.getBoundingClientRect().width)).toBeLessThan(original)
    await expect.poll(() => stored(page, id)).toContain('/CropBox')
    await trigger.click()
    await expect(crop.getByRole('spinbutton', { name: 'Left (pt)' })).toHaveValue('100')
    const cropped = await canvas.evaluate((el) => el.getBoundingClientRect().width)
    await crop.getByRole('button', { name: 'Reset crop' }).click()
    await expect(crop.getByRole('spinbutton', { name: 'Left (pt)' })).toHaveValue('0')
    await expect.poll(() => canvas.evaluate((el) => el.getBoundingClientRect().width)).toBe(cropped)
    await crop.getByRole('button', { name: 'Apply crop' }).click()
    await expect.poll(() => canvas.evaluate((el) => el.getBoundingClientRect().width)).toBe(original)
    await tab(page, 'Home')
    await page.getByRole('button', { name: 'Find', exact: true }).click()
    await page.getByRole('searchbox').fill('Secret')
    await expect(page.getByTestId('pdf-find-count')).toHaveText('Match 1 of 1')
  })

  test('the native PDF page organizer opens on phones and keeps keyboard focus and the last page safe', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    const id = await upload(page)
    await page.goto(`/office/${id}?core=1`)
    await expect(page.getByTestId('engine-page').first()).toBeVisible({ timeout: 90_000 })
    const trigger = page.getByRole('button', { name: 'Pages', exact: true })
    await trigger.press('Enter')
    const sheet = page.getByRole('dialog', { name: 'Pages' })
    await expect(sheet.getByTestId('pdf-thumb-0')).toBeVisible()
    await expect(sheet.getByRole('button', { name: 'Delete page' })).toBeDisabled()
    const checkbox = sheet.getByRole('checkbox', { name: 'Select page 1' })
    await checkbox.press('Space')
    await expect(checkbox).not.toBeChecked()
    await expect(sheet.getByRole('button', { name: 'Rotate page' })).toBeDisabled()
    await checkbox.press('Space')
    const cropTrigger = sheet.getByRole('button', { name: 'Crop pages' })
    await cropTrigger.click()
    const crop = sheet.getByRole('form', { name: 'Crop pages' })
    await expect(crop).toBeVisible()
    await expect(page.getByRole('dialog')).toHaveCount(1)
    await crop.getByRole('spinbutton', { name: 'Top (pt)' }).fill('24')
    await crop.getByRole('button', { name: 'Cancel' }).click()
    await expect(cropTrigger).toBeFocused()
    await expect(sheet.getByTestId('pdf-thumb-0')).toBeVisible()
    await sheet.getByRole('button', { name: 'Close', exact: true }).click()
    await expect(sheet).not.toBeVisible()
    await expect(trigger).toBeFocused()
  })
})

test.describe('german screenshots', () => {
  test.use({ locale: 'de-DE' })

  test('the editor in german at 1440 light, 1440 dark and 390', async ({ page }) => {
    const id = await upload(page)
    await open(page, id)
    await expect(page.getByTestId('engine-status-page')).toHaveText('Seite 1 von 1')
    await page.getByRole('button', { name: 'Suchen', exact: true }).click()
    await page.getByRole('searchbox').fill('Alpha')
    await expect(page.getByTestId('pdf-match-current')).toBeVisible()
    await page.emulateMedia({ colorScheme: 'light' })
    await page.screenshot({ path: `${SHOTS}/pdf-1440-light.png` })
    await page.emulateMedia({ colorScheme: 'dark' })
    await page.screenshot({ path: `${SHOTS}/pdf-1440-dark.png` })
    await page.emulateMedia({ colorScheme: 'light' })
    await page.setViewportSize({ width: 390, height: 844 })
    await page.screenshot({ path: `${SHOTS}/pdf-390.png` })
  })
})
