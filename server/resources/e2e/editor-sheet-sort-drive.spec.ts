import { readFileSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { putFile, rootFolderId, signIn, unique } from './helpers'

test('Drive saves a two-level sort without shifting headers or adjacent columns', async ({ page }) => {
  test.skip(process.env.E2E_REAL !== '1', 'Requires authenticated Drive and the native spreadsheet engine')
  await signIn(page)
  const root = await rootFolderId(page)
  const name = `${unique('sort')}.xlsx`
  await putFile(page, root, name, readFileSync('resources/e2e/fixtures/sort-records.xlsx'), 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet')
  const listing = await page.request.get(`/files/folders/${root}/children`, { headers: { Accept: 'application/json' } })
  expect(listing.ok()).toBe(true)
  const { entries }: { entries: { id: number; name: string }[] } = await listing.json()
  const file = entries.find((entry) => entry.name === name)
  if (!file) throw new Error('Uploaded workbook was not listed')
  await page.goto(`/office/${file.id}?core=1`)
  const cell = (row: number, col: number) => page.locator(`[data-cell="${row}:${col}"]`)
  await expect(cell(1, 2)).toHaveText('A-low', { timeout: 90_000 })
  await page.getByRole('tab', { name: 'Data', exact: true }).click()
  await page.getByRole('button', { name: 'Custom Sort', exact: true }).click()
  const dialog = page.getByRole('dialog', { name: 'Custom Sort' })
  await dialog.getByLabel('Cell range').fill('A1:C5')
  await dialog.getByRole('button', { name: 'Add sort level' }).click()
  await dialog.getByRole('button', { name: 'Order for level 2' }).click()
  await page.getByRole('menuitem', { name: 'Descending' }).click()
  const saved = page.waitForResponse((response) =>
    new URL(response.url()).pathname === `/office/${file.id}/bytes` && response.request().method() === 'PUT')
  await dialog.getByRole('button', { name: 'Sort rows' }).click()
  expect((await saved).ok()).toBe(true)
  await page.reload()
  await expect(cell(1, 2)).toHaveText('A-high', { timeout: 90_000 })
  await expect(cell(0, 0)).toHaveText('Team')
  await expect(cell(2, 2)).toHaveText('A-low')
  await expect(cell(3, 2)).toHaveText('B-high')
  await expect(cell(4, 2)).toHaveText('B-low')
  await expect(cell(1, 3)).toHaveText('fixed-1')
  await expect(cell(4, 3)).toHaveText('fixed-4')
})
