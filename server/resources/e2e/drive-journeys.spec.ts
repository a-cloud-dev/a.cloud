import { existsSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { row, seedWorkspace, signIn } from './helpers'

for (const layout of ['list', 'grid']) {
  test(`the ${layout} menu trashes only its target and offers undo`, async ({ page }) => {
    await signIn(page)
    const { folderId } = await seedWorkspace(page, 'Actions')
    await page.goto(`/files/folders/${folderId}`)
    if (layout === 'grid') await page.getByRole('button', { name: 'Grid layout' }).click()
    const select = page.getByRole('checkbox', { name: 'Select notes.txt' })
    await select.check()
    await expect(select).toBeChecked()
    const target = layout === 'list' ? row(page, /budget\.csv/) : page.getByRole('gridcell', { name: /budget\.csv/ })
    await target.getByRole('button', { name: 'More actions' }).click()
    await page.getByRole('menuitem', { name: /Move to trash/ }).click()
    await expect(target).toHaveCount(0)
    await expect(select).toBeVisible()
    await page.getByRole('button', { name: 'Undo' }).click()
    await expect(target).toBeVisible()
  })
}

test('New and the command palette hide unavailable Office formats without hiding upload', async ({ page }) => {
  const someBundled = ['document', 'spreadsheet', 'presentation'].some((kind) =>
    ['worker.js', 'acloud_editor_wasm_bg.wasm'].every((name) =>
      existsSync(new URL(`../js/generated/editor/${kind}/${name}`, import.meta.url)),
    ),
  )
  test.skip(process.env.E2E_REAL === '1' || someBundled, 'Requires the mock server and a web build without bundled Office engines')
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'Without editors')
  await page.goto(`/files/folders/${folderId}`)
  await page.getByRole('button', { name: 'New', exact: true }).first().click()
  await expect(page.getByRole('menuitem', { name: 'New folder', exact: true })).toBeVisible()
  await expect(page.getByRole('menuitem', { name: 'File upload', exact: true })).toBeVisible()
  await expect(page.getByRole('menuitem', { name: /^(Document|Spreadsheet|Presentation|Template gallery)$/ })).toHaveCount(0)
  await page.keyboard.press('Escape')

  await page.keyboard.press('Control+k')
  const palette = page.getByRole('dialog')
  await expect(palette).toBeVisible()
  await expect(palette.getByText('New: Contact', { exact: true })).toBeVisible()
  await expect(palette.getByText(/^(New: (Document|Spreadsheet|Presentation)|Template gallery)$/)).toHaveCount(0)
})

test('create a presentation, return to its folder and reopen by name', async ({ page }) => {
  test.skip(process.env.E2E_REAL !== '1', 'Requires the Office converter and browser engine')
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'Presentations')
  await page.goto(`/files/folders/${folderId}`)
  await page.getByRole('button', { name: 'New', exact: true }).first().click()
  await page.getByRole('menuitem', { name: 'Presentation', exact: true }).click()
  await expect(page.getByTestId('engine-editor')).toBeVisible({ timeout: 60_000 })
  const editor = page.url()
  await page.getByRole('button', { name: 'Back to Files' }).click()
  await expect(page).toHaveURL(`/files/folders/${folderId}?select=${editor.split('/').pop()}`)
  const file = row(page, /Untitled presentation\.pptx/)
  await expect(file).toHaveAttribute('aria-selected', 'true')
  await file.getByRole('button', { name: 'Untitled presentation.pptx', exact: true }).click()
  await expect(page).toHaveURL(editor)
  await expect(page.getByTestId('engine-editor')).toBeVisible()
})

for (const [kind, title, extension] of [['Document', 'Résumé', 'docx'], ['Spreadsheet', 'Budget', 'xlsx'], ['Presentation', 'Pitch deck', 'pptx']] as const) {
  test(`create a file from the template gallery in its folder: ${kind}`, async ({ page }) => {
    test.skip(process.env.E2E_REAL !== '1', 'Requires the Office converter and browser engine')
    await signIn(page)
    const { folderId } = await seedWorkspace(page, 'Gallery')
    await page.goto(`/files/folders/${folderId}`)
    await page.getByRole('button', { name: 'New', exact: true }).first().click()
    await page.getByRole('menuitem', { name: 'Template gallery' }).click()
    const gallery = page.getByRole('dialog', { name: 'Template gallery' })
    await gallery.getByRole('tab', { name: kind }).click()
    const card = gallery.getByRole('button', { name: title, exact: true })
    await expect.poll(() => card.locator('img').evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0)
    await card.click()
    await expect(page.getByTestId('engine-editor')).toBeVisible({ timeout: 60_000 })
    await page.getByRole('button', { name: 'Back to Files' }).click()
    await expect(row(page, new RegExp(`${title}\\.${extension}`))).toHaveAttribute('aria-selected', 'true')
  })
}
