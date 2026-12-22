import { expect, test, type Locator, type Page } from '@playwright/test'
import { row, seedWorkspace, signIn } from './helpers'

const helveticaSourcePdf = Buffer.from([
  'JVBERi0xLjQKMSAwIG9iago8PCAvVHlwZSAvQ2F0YWxvZyAvUGFnZXMgMiAwIFIgPj4KZW5kb2JqCjIgMCBvYmoKPDwgL1R5',
  'cGUgL1BhZ2VzIC9LaWRzIFszIDAgUl0gL0NvdW50IDEgPj4KZW5kb2JqCjMgMCBvYmoKPDwgL1R5cGUgL1BhZ2UgL1BhcmVu',
  'dCAyIDAgUiAvTWVkaWFCb3ggWzAgMCAzMDAgMjIwXSAvQ29udGVudHMgNCAwIFIgL1Jlc291cmNlcyA8PCAvRm9udCA8PCAv',
  'RjEgNSAwIFIgPj4gPj4gPj4KZW5kb2JqCjQgMCBvYmoKPDwgL0xlbmd0aCA2OCA+PgpzdHJlYW0KQlQgL0YxIDE0IFRmIDMw',
  'IDE1NyBUZCAoUmVmOiAxMjM0KSBUaiAwIC0yOSBUZCAoRG8gbm90IHRvdWNoLikgVGogRVQKZW5kc3RyZWFtCmVuZG9iago1',
  'IDAgb2JqCjw8IC9UeXBlIC9Gb250IC9TdWJ0eXBlIC9UeXBlMSAvQmFzZUZvbnQgL0hlbHZldGljYSAvRW5jb2RpbmcgL1dp',
  'bkFuc2lFbmNvZGluZyA+PgplbmRvYmoKeHJlZgowIDYKMDAwMDAwMDAwMCA2NTUzNSBmIAowMDAwMDAwMDA5IDAwMDAwIG4g',
  'CjAwMDAwMDAwNTggMDAwMDAgbiAKMDAwMDAwMDExNSAwMDAwMCBuIAowMDAwMDAwMjQxIDAwMDAwIG4gCjAwMDAwMDAzNTkg',
  'MDAwMDAgbiAKdHJhaWxlcgo8PCAvU2l6ZSA2IC9Sb290IDEgMCBSID4+CnN0YXJ0eHJlZgo0NTYKJSVFT0YK',
].join(''), 'base64')
const name = 'helvetica-source.pdf'
const oldText = 'Ref: 1234'
const updatedText = 'Ref: 567'
const unaffectedText = 'Do not touch.'
const notRedaction = 'This edits the PDF text. It is not redaction: earlier text may still exist in the file history.'

async function openFromDrive(page: Page): Promise<string> {
  const pattern = /^\/office\/\d+$/
  await row(page, /helvetica-source\.pdf/).getByRole('button', { name, exact: true }).click()
  await expect(page).toHaveURL((url) => pattern.test(url.pathname) && !url.searchParams.has('core'))
  await expect(page.getByTestId('engine-editor')).toBeVisible({ timeout: 90_000 })
  await expect(page.getByTestId('engine-status-page')).toHaveText('Page 1 of 1')
  return new URL(page.url()).pathname
}

async function editTextList(page: Page): Promise<Locator> {
  await page.getByRole('button', { name: 'Edit text', exact: true }).click()
  await page.getByRole('button', { name: 'List of lines', exact: true }).click()
  const list = page.getByRole('region', { name: 'List of lines' })
  await expect(list.getByRole('combobox', { name: 'Editable line' })).toBeVisible()
  return list
}

function sourceLine(dialog: Locator, number: number, text: string): Locator {
  return dialog.getByRole('option', { name: `${number}. ${text}`, exact: true })
}

test('Drive saves replacement of existing PDF page text without losing a neighboring line', async ({ page }, testInfo) => {
  test.skip(process.env.E2E_REAL !== '1', 'Requires the real a.cloud server and PDF WASM with source-text editing')
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'PDF source text')
  const folder = `/files/folders/${folderId}`
  await page.goto(folder)
  await page.getByRole('button', { name: 'New', exact: true }).first().click()
  const chooser = page.waitForEvent('filechooser')
  await page.getByRole('menuitem', { name: 'File upload' }).click()
  await (await chooser).setFiles({ name, mimeType: 'application/pdf', buffer: helveticaSourcePdf })
  const office = await openFromDrive(page)

  const toolbar = page.getByRole('button', { name: 'Edit text', exact: true })
  await toolbar.click()
  const original = page.getByRole('button', { name: `Edit: ${oldText}`, exact: true })
  await expect(page.getByRole('button', { name: `Edit: ${unaffectedText}`, exact: true })).toBeVisible()
  const before = await original.boundingBox()
  expect(before).not.toBeNull()
  await original.focus()
  await original.press('Enter')
  const replacement = page.getByRole('textbox', { name: 'Replacement text' })
  await expect(replacement).toBeFocused()
  await expect(replacement).toHaveValue(oldText)
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(page.getByText(notRedaction, { exact: true })).toBeInViewport({ ratio: 1 })
  const location = await replacement.boundingBox()
  expect(location).not.toBeNull()
  if (!before || !location) throw new Error('Editor and source bounds must be visible')
  for (const key of ['x', 'y', 'width', 'height'] as const) {
    expect(Math.abs(location[key] - before[key])).toBeLessThan(1)
  }
  await replacement.fill('Ref: 0000')
  await replacement.press('Escape')
  await expect(replacement).toHaveCount(0)
  await expect(original).toBeFocused()
  await original.press('Enter')
  await expect(replacement).toHaveValue(oldText)
  await replacement.fill(updatedText)
  await expect(page.getByRole('button', { name: 'Apply text change', exact: true })).toBeEnabled()
  await page.getByTestId('engine-editor').screenshot({ path: testInfo.outputPath('pdf-in-place-text.png'), animations: 'disabled' })
  const [saved] = await Promise.all([
    page.waitForResponse((response) =>
      new URL(response.url()).pathname === `${office}/bytes` && response.request().method() === 'PUT',
    ),
    replacement.press('Enter'),
  ])
  expect(saved.ok(), `PDF bytes save returned HTTP ${saved.status()}`).toBe(true)
  await expect(replacement).toHaveCount(0)

  await page.getByRole('button', { name: 'Back to Files' }).click()
  await expect(page).toHaveURL((url) => url.pathname === folder)
  expect(await openFromDrive(page)).toBe(office)
  await expect(page.getByTestId('pdf-annotation')).toHaveCount(0)

  const reopened = await editTextList(page)
  await expect(sourceLine(reopened, 1, updatedText)).toHaveCount(1)
  await expect(sourceLine(reopened, 2, unaffectedText)).toHaveCount(1)
  await expect(sourceLine(reopened, 1, oldText)).toHaveCount(0)
  await expect(reopened.getByRole('option')).toHaveCount(3)
  await expect(reopened.getByText(notRedaction, { exact: true })).toBeInViewport({ ratio: 1 })
  await expect(page.getByText(notRedaction, { exact: true })).toHaveCount(1)
  await reopened.getByRole('button', { name: 'Cancel', exact: true }).click()

  await page.getByRole('button', { name: 'Find', exact: true }).click()
  const search = page.getByRole('searchbox', { name: 'Find in document' })
  await search.fill(updatedText)
  await expect(page.getByTestId('pdf-find-count')).toHaveText('Match 1 of 1')
  await search.fill(oldText)
  await expect(page.getByTestId('pdf-find-count')).toHaveText('No matches')
  await search.fill(unaffectedText)
  await expect(page.getByTestId('pdf-find-count')).toHaveText('Match 1 of 1')
})
