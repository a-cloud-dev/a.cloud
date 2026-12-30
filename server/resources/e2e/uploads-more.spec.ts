import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test } from './fixtures'
import { openFolder, row, seedWorkspace, signIn } from './helpers'

test.beforeEach(async ({ page }) => {
  await signIn(page)
})

async function pickFiles(page: import('@playwright/test').Page, menuItem: string, files: Parameters<import('@playwright/test').FileChooser['setFiles']>[0]) {
  await page.getByRole('button', { name: 'New', exact: true }).first().click()
  const chooser = page.waitForEvent('filechooser')
  await page.getByRole('menuitem', { name: menuItem }).click()
  await (await chooser).setFiles(files)
}

test('cancelling a running upload leaves no file behind', async ({ page }) => {
  const { folderId } = await seedWorkspace(page, 'Cancel')
  await page.goto(`/files/folders/${folderId}`)
  await page.route('**/files?parentId=*', () => {})
  const cut = page.waitForEvent('requestfailed', (request) => request.url().includes('/files?parentId='))
  await pickFiles(page, 'File upload', [{ name: 'slow.bin', mimeType: 'application/octet-stream', buffer: Buffer.alloc(200_000, 1) }])
  const card = page.getByRole('region', { name: 'Uploads' })
  await card.getByRole('button', { name: 'Cancel upload' }).click()
  await expect(card.getByText('Cancelled')).toBeVisible()
  await cut
  await page.unroute('**/files?parentId=*')
  await expect(row(page, /slow\.bin/)).toHaveCount(0)
})

test('a failed upload can be retried', async ({ page }) => {
  const { folderId } = await seedWorkspace(page, 'Retry')
  await page.goto(`/files/folders/${folderId}`)
  await page.route('**/files?parentId=*', (route) => route.abort())
  await pickFiles(page, 'File upload', [{ name: 'again.txt', mimeType: 'text/plain', buffer: Buffer.from('retry me') }])
  const card = page.getByRole('region', { name: 'Uploads' })
  await expect(card.getByText('Upload failed')).toBeVisible()
  await page.unroute('**/files?parentId=*')
  await card.getByRole('button', { name: 'Try again' }).click()
  await expect(row(page, /again\.txt/)).toBeVisible()
})

test('a whole folder is uploaded with its structure', async ({ page }) => {
  const { folderId } = await seedWorkspace(page, 'Tree')
  const root = mkdtempSync(join(tmpdir(), 'acloud-tree-'))
  const top = join(root, 'Project')
  mkdirSync(join(top, 'docs'), { recursive: true })
  writeFileSync(join(top, 'readme.txt'), 'hello')
  writeFileSync(join(top, 'docs', 'spec.txt'), 'nested')
  await page.goto(`/files/folders/${folderId}`)
  await pickFiles(page, 'Folder upload', top)
  await expect(row(page, /Project/)).toBeVisible()
  await expect(page.getByRole('region', { name: 'Uploads' }).getByText('2 uploads complete')).toBeVisible()
  await openFolder(page, 'Project')
  await expect(row(page, /readme\.txt/)).toBeVisible()
  await openFolder(page, 'docs')
  await expect(row(page, /spec\.txt/)).toBeVisible()
})

test('a link with an expiry date opens for a stranger', async ({ page, browser }) => {
  const { folderId } = await seedWorkspace(page, 'Expiry')
  await page.goto(`/files/folders/${folderId}`)
  await row(page, /notes\.txt/).click()
  await page.getByRole('button', { name: 'Share', exact: true }).first().click()
  const dialog = page.getByRole('dialog', { name: /Share “notes\.txt”/ })
  await dialog.getByRole('button', { name: 'General access' }).click()
  await page.getByRole('menuitem', { name: 'Anyone with the link' }).click()
  const later = new Date(Date.now() + 2 * 86_400_000)
  const typed = `${String(later.getMonth() + 1).padStart(2, '0')}/${String(later.getDate()).padStart(2, '0')}/${later.getFullYear()}`
  await dialog.getByLabel('Link expires').fill(typed)
  await dialog.getByLabel('Link expires').press('Enter')
  await expect(dialog.getByLabel('Link expires')).toHaveValue(typed)
  const listing: { entries: { id: number; name: string }[] } = await (await page.request.get(`/files/folders/${folderId}/children`, { headers: { Accept: 'application/json' } })).json()
  const id = listing.entries.find((entry) => entry.name === 'notes.txt')?.id
  await expect.poll(async () => {
    const shares: { expiresAt: number | null; grantee: { kind: string } }[] = await (await page.request.get(`/files/${id}/shares`, { headers: { Accept: 'application/json' } })).json()
    return shares.find((share) => share.grantee.kind === 'link')?.expiresAt ?? null
  }).not.toBeNull()
  const shares: { grantee: { kind: string; url?: string } }[] = await (await page.request.get(`/files/${id}/shares`, { headers: { Accept: 'application/json' } })).json()
  const url = shares.find((share) => share.grantee.kind === 'link')?.grantee.url
  if (!url) throw new Error('no link')
  const guest = await browser.newContext({ baseURL: page.url().split('/files')[0] })
  const guestPage = await guest.newPage()
  await guestPage.goto(url)
  await expect(guestPage.getByText('notes.txt').first()).toBeVisible()
  await guest.close()
})
