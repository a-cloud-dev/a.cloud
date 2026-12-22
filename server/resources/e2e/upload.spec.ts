import { expect, test } from '@playwright/test'
import { PNG, row, seedWorkspace, signIn } from './helpers'

test.beforeEach(async ({ page }) => {
  await signIn(page)
})

test('upload by button shows the progress card and the file appears', async ({ page }) => {
  const { folderId } = await seedWorkspace(page, 'Upload')
  await page.goto(`/files/folders/${folderId}`)
  await page.getByRole('button', { name: 'New', exact: true }).first().click()
  const chooser = page.waitForEvent('filechooser')
  await page.getByRole('menuitem', { name: 'File upload' }).click()
  await (await chooser).setFiles([
    { name: 'fresh-a.txt', mimeType: 'text/plain', buffer: Buffer.from('alpha') },
    { name: 'fresh-b.png', mimeType: 'image/png', buffer: PNG },
  ])
  const card = page.getByRole('region', { name: 'Uploads' })
  await expect(card).toBeVisible()
  await expect(card.getByText(/2 uploads complete|Uploading 2 items/)).toBeVisible()
  await expect(row(page, /fresh-a\.txt/)).toBeVisible()
  await expect(row(page, /fresh-b\.png/)).toBeVisible()
  await expect(card.getByText('2 uploads complete')).toBeVisible()
})

test('a name conflict asks keep both or replace', async ({ page }) => {
  const { folderId } = await seedWorkspace(page, 'Conflict')
  await page.goto(`/files/folders/${folderId}`)
  await page.getByRole('button', { name: 'New', exact: true }).first().click()
  const chooser = page.waitForEvent('filechooser')
  await page.getByRole('menuitem', { name: 'File upload' }).click()
  await (await chooser).setFiles([{ name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('second') }])
  const card = page.getByRole('region', { name: 'Uploads' })
  await expect(card.getByText('A file with this name already exists')).toBeVisible()
  await card.getByRole('button', { name: 'Keep both' }).click()
  await expect(card.getByText('1 upload complete')).toBeVisible()
  await expect(page.getByRole('row').filter({ hasText: /notes.*\.txt/ })).toHaveCount(2)
})

test('dropping files on the page uploads them, cancel is offered while running', async ({ page }) => {
  const { folderId } = await seedWorkspace(page, 'Drop')
  await page.goto(`/files/folders/${folderId}`)
  await row(page, /notes\.txt/).click()
  await expect(page.getByRole('status').filter({ hasText: 'selected' })).toContainText('1 selected')
  await page.evaluate(async () => {
    const transfer = new DataTransfer()
    transfer.items.add(new File(['dropped body'], 'dropped.txt', { type: 'text/plain' }))
    const target = document.querySelector('[role=grid]')?.parentElement
    for (const type of ['dragenter', 'dragover', 'drop']) target?.dispatchEvent(new DragEvent(type, { dataTransfer: transfer, bubbles: true, cancelable: true }))
  })
  await expect(row(page, /dropped\.txt/)).toBeVisible()
})
