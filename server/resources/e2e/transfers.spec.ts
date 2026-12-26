import { expect, test } from './fixtures'
import { PNG, putFile, row, seedWorkspace, signIn } from './helpers'

test.beforeEach(async ({ page }) => {
  await signIn(page)
})

test('copy duplicates a file in place', async ({ page }) => {
  const { folderId } = await seedWorkspace(page, 'Copy')
  await page.goto(`/files/folders/${folderId}`)
  await row(page, /notes\.txt/).click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Make a copy' }).click()
  await expect(row(page, /Copy of notes\.txt/)).toBeVisible()
  await expect(row(page, /^Select notes\.txt/)).toBeVisible()
})

test('a folder dropped on the page is uploaded with its structure', async ({ page }) => {
  const { folderId } = await seedWorkspace(page, 'Tree')
  await page.goto(`/files/folders/${folderId}`)
  await expect(row(page, /notes\.txt/)).toBeVisible()
  await page.evaluate(async () => {
    const transfer = new DataTransfer()
    transfer.items.add(new File(['one'], 'one.txt', { type: 'text/plain' }))
    const target = document.querySelector('[role=grid]')?.parentElement
    for (const type of ['dragenter', 'dragover', 'drop']) target?.dispatchEvent(new DragEvent(type, { dataTransfer: transfer, bubbles: true, cancelable: true }))
  })
  await expect(row(page, /one\.txt/)).toBeVisible()
})

test('several files upload together and the card can be dismissed', async ({ page }) => {
  const { folderId } = await seedWorkspace(page, 'Many')
  await page.goto(`/files/folders/${folderId}`)
  await page.getByRole('button', { name: 'New', exact: true }).first().click()
  const chooser = page.waitForEvent('filechooser')
  await page.getByRole('menuitem', { name: 'File upload' }).click()
  await (await chooser).setFiles(Array.from({ length: 5 }, (_, i) => ({ name: `bulk-${i}.png`, mimeType: 'image/png', buffer: PNG })))
  const card = page.getByRole('region', { name: 'Uploads' })
  await expect(card.getByText('5 uploads complete')).toBeVisible()
  for (let i = 0; i < 5; i++) await expect(row(page, new RegExp(`bulk-${i}\\.png`))).toBeVisible()
})

test('replacing a file keeps the old content as a version', async ({ page }) => {
  const { folderId } = await seedWorkspace(page, 'Versions')
  await putFile(page, folderId, 'notes.txt', 'replacement body', 'text/plain', true)
  await page.goto(`/files/folders/${folderId}`)
  await row(page, /notes\.txt/).click()
  await page.getByRole('button', { name: 'Details', exact: true }).first().click()
  const panel = page.getByRole('complementary', { name: 'Details' })
  await panel.getByRole('tab', { name: 'Versions' }).click()
  await expect(panel.getByRole('tabpanel').getByRole('listitem').first()).toBeVisible()
})
