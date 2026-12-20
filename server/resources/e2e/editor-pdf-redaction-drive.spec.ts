import { expect, test, type Page } from '@playwright/test'
import { putFile, row, seedWorkspace, signIn, unique } from './helpers'

const fixture = Buffer.from([
  'JVBERi0xLjQKMSAwIG9iago8PCAvVHlwZSAvQ2F0YWxvZyAvUGFnZXMgMiAwIFIgPj4KZW5kb2JqCjIgMCBvYmoKPDwgL1R5cGUg',
  'L1BhZ2VzIC9LaWRzIFszIDAgUl0gL0NvdW50IDEgPj4KZW5kb2JqCjMgMCBvYmoKPDwgL1R5cGUgL1BhZ2UgL1BhcmVudCAyIDAg',
  'UiAvTWVkaWFCb3ggWzAgMCAzNDAgMjQwXSAvQ29udGVudHMgNCAwIFIgL1Jlc291cmNlcyA8PCAvRm9udCA8PCAvRjEgNSAwIFIg',
  'Pj4gPj4gPj4KZW5kb2JqCjQgMCBvYmoKPDwgL0xlbmd0aCA2NiA+PgpzdHJlYW0KQlQgL0YxIDE0IFRmIDUwIDE4MCBUZCAoQ0FT',
  'RTkzNzUxKSBUaiAwIC00NSBUZCAoTkVJR0hCT1I3NDYpIFRqIEVUCmVuZHN0cmVhbQplbmRvYmoKNSAwIG9iago8PCAvVHlwZSAv',
  'Rm9udCAvU3VidHlwZSAvVHlwZTEgL0Jhc2VGb250IC9Db3VyaWVyID4+CmVuZG9iagp4cmVmCjAgNgowMDAwMDAwMDAwIDY1NTM1',
  'IGYgCjAwMDAwMDAwMDkgMDAwMDAgbiAKMDAwMDAwMDA1OCAwMDAwMCBuIAowMDAwMDAwMTE1IDAwMDAwIG4gCjAwMDAwMDAyNDEg',
  'MDAwMDAgbiAKMDAwMDAwMDM1NyAwMDAwMCBuIAp0cmFpbGVyCjw8IC9TaXplIDYgL1Jvb3QgMSAwIFIgPj4Kc3RhcnR4cmVmCjQy',
  'NQolJUVPRgo=',
].join(''), 'base64')

const target = 'CASE93751'
const neighbor = 'NEIGHBOR746'

async function open(page: Page, folder: string, name: string) {
  await page.goto(folder)
  await row(page, name).getByRole('button', { name, exact: true }).click()
  await expect(page).toHaveURL((url) => /^\/office\/\d+$/.test(url.pathname))
  await expect(page.getByTestId('engine-page').first()).toBeVisible({ timeout: 90_000 })
  return new URL(page.url()).pathname
}

test('Drive stores a rewritten PDF after applying a text redaction', async ({ page }) => {
  test.skip(process.env.E2E_REAL !== '1', 'Requires the real a.cloud server and PDF WASM')
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'PDF redaction')
  const folder = `/files/folders/${folderId}`
  const name = `${unique('redact-vector-text')}.pdf`
  const input = fixture
  expect(input.includes(Buffer.from(target))).toBe(true)
  await putFile(page, folderId, name, input, 'application/pdf')
  const office = await open(page, folder, name)
  await page.getByRole('button', { name: 'Find', exact: true }).click()
  await page.getByRole('searchbox').fill(target)
  const found = page.getByTestId('pdf-match-current')
  await expect(found).toBeVisible()
  const box = await found.boundingBox()
  if (!box) throw new Error('redaction target has no page coordinates')
  await page.getByRole('tab', { name: 'Redact', exact: true }).click()
  await page.getByRole('button', { name: 'Mark for Redaction', exact: true }).click()
  await page.mouse.move(box.x - 2, box.y - 2)
  await page.mouse.down()
  await page.mouse.move(box.x + box.width + 2, box.y + box.height + 2, { steps: 10 })
  await page.mouse.up()
  const apply = page.getByRole('button', { name: 'Apply Redactions', exact: true })
  await expect(apply).toBeEnabled()
  const saved = page.waitForResponse((response) =>
    new URL(response.url()).pathname === `${office}/bytes` && response.request().method() === 'PUT'
  )
  await apply.click()
  expect((await saved).ok()).toBe(true)

  await expect.poll(async () => {
    const response = await page.request.get(office.replace('/office/', '/files/') + '/content')
    expect(response.ok()).toBe(true)
    const bytes = await response.body()
    return !bytes.equals(input) && !bytes.includes(Buffer.from(target)) && !bytes.includes(Buffer.from('/Prev'))
  }).toBe(true)

  expect(await open(page, folder, name)).toBe(office)
  await page.getByRole('button', { name: 'Find', exact: true }).click()
  const search = page.getByRole('searchbox')
  await search.fill(target)
  await expect(page.getByTestId('pdf-find-count')).toHaveText('No matches')
  await search.fill(neighbor)
  await expect(page.getByTestId('pdf-find-count')).toHaveText('Match 1 of 1')
})
