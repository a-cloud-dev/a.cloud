import { expect, test, type Page } from '@playwright/test'
import { row, seedWorkspace, signIn } from './helpers'

const name = 'ocr-source.pdf'
const searchable = 'ocr-source-searchable.pdf'
const phrases = ['HELLO WORLD', 'EXISTING TEXT', 'SECOND PAGE'] as const

async function scan(page: Page) {
  const scans = await page.evaluate((texts) => {
    const canvas = document.createElement('canvas')
    canvas.width = 750
    canvas.height = 225
    const context = canvas.getContext('2d')
    if (!context) throw Error('Canvas unavailable')
    return texts.map((text) => {
      context.fillStyle = '#fff'
      context.fillRect(0, 0, 750, 225)
      context.fillStyle = '#000'
      context.font = '56px sans-serif'
      context.fillText(text, 60, 110)
      return canvas.toDataURL('image/jpeg').split(',')[1]
    })
  }, [phrases[0], phrases[2]])
  const imagePage = (contentId: number, imageId: number, encoded: string) => {
    const jpeg = Buffer.from(encoded, 'base64')
    const drawing = 'q 250 0 0 75 0 0 cm /Image Do Q'
    return [
      Buffer.from(`<< /Type /Page /Parent 2 0 R /MediaBox [0 0 250 75] /Contents ${contentId} 0 R /Resources << /XObject << /Image ${imageId} 0 R >> >> >>`),
      Buffer.from(`<< /Length ${drawing.length} >>\nstream\n${drawing}\nendstream`),
      Buffer.concat([Buffer.from(`<< /Type /XObject /Subtype /Image /Width 750 /Height 225 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length ${jpeg.length} >>\nstream\n`), jpeg, Buffer.from('\nendstream')]),
    ]
  }
  const text = `BT /F1 14 Tf 20 40 Td (${phrases[1]}) Tj ET`
  const objects = [
    Buffer.from('<< /Type /Catalog /Pages 2 0 R >>'),
    Buffer.from('<< /Type /Pages /Count 3 /Kids [3 0 R 6 0 R 9 0 R] >>'),
    ...imagePage(4, 5, scans[0]),
    Buffer.from('<< /Type /Page /Parent 2 0 R /MediaBox [0 0 250 75] /Contents 7 0 R /Resources << /Font << /F1 8 0 R >> >> >>'),
    Buffer.from(`<< /Length ${text.length} >>\nstream\n${text}\nendstream`),
    Buffer.from('<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>'),
    ...imagePage(10, 11, scans[1]),
  ]
  let pdf = Buffer.from('%PDF-1.6\n')
  const xrefs = objects.map((object, index) => {
    const offset = pdf.length
    pdf = Buffer.concat([pdf, Buffer.from(`${index + 1} 0 obj\n`), object, Buffer.from('\nendobj\n')])
    return `${String(offset).padStart(10, '0')} 00000 n \n`
  })
  const size = objects.length + 1
  return Buffer.concat([pdf, Buffer.from(`xref\n0 ${size}\n0000000000 65535 f \n${xrefs.join('')}trailer\n<< /Size ${size} /Root 1 0 R >>\nstartxref\n${pdf.length}\n%%EOF\n`)])
}

async function upload(page: Page, name: string, buffer: Buffer) {
  await page.getByRole('button', { name: 'New', exact: true }).first().click()
  const chooser = page.waitForEvent('filechooser')
  await page.getByRole('menuitem', { name: 'File upload' }).click()
  await (await chooser).setFiles({ name, mimeType: 'application/pdf', buffer })
}

async function open(page: Page, file: string) {
  await row(page, file).getByRole('button', { name: file, exact: true }).click()
  await expect(page.getByTestId('engine-editor')).toBeVisible({ timeout: 90_000 })
}

test('Drive makes a searchable copy locally without writing the source PDF', async ({ page }) => {
  test.skip(process.env.E2E_REAL !== '1', 'Requires production PDF WASM and packaged offline OCR models')
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'PDF OCR')
  const folder = `/files/folders/${folderId}`
  await page.goto(folder)
  await upload(page, name, await scan(page))
  await open(page, name)
  const origin = new URL(page.url()).origin
  const outbound: string[] = []
  const writes: string[] = []
  page.on('request', (request) => {
    const url = new URL(request.url())
    if (url.protocol.startsWith('http') && url.origin !== origin) outbound.push(url.origin)
    if (request.method() === 'PUT' && url.pathname.endsWith('/bytes')) writes.push(url.pathname)
  })
  const ocr = page.getByRole('button', { name: 'Make searchable copy', exact: true })
  await expect(ocr).toBeVisible({ timeout: 30_000 })
  const copy = page.waitForEvent('download', { timeout: 60_000 })
  await ocr.click()
  const download = await copy
  expect(download.suggestedFilename()).toBe(searchable)
  const stream = await download.createReadStream()
  if (!stream) throw new Error('Searchable PDF download unavailable')
  const chunks: Buffer[] = []
  for await (const chunk of stream) chunks.push(chunk)
  expect(writes).toEqual([])
  expect(outbound).toEqual([])
  await expect(page.getByRole('status').filter({ hasText: 'Downloaded searchable copy' })).toContainText('on 2 pages')
  await page.getByRole('button', { name: 'Back to Files' }).click()
  await page.waitForURL((url) => url.pathname === folder)
  await upload(page, searchable, Buffer.concat(chunks))
  await open(page, searchable)
  await expect(ocr).toHaveCount(0)
  await page.getByRole('button', { name: 'Find', exact: true }).click()
  for (const phrase of phrases) {
    await page.getByRole('searchbox', { name: 'Find in document' }).fill(phrase)
    await expect(page.getByTestId('pdf-find-count')).toHaveText('Match 1 of 1')
  }
})
