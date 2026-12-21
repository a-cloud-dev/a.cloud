import { readFileSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { putFile, rootFolderId, signIn, unique } from './helpers'

test('Drive finds and replaces text in XLSX cells without modifying adjacent data', async ({ page }) => {
  test.skip(process.env.E2E_REAL !== '1', 'Requires authenticated Drive and the native spreadsheet engine')
  await signIn(page)
  const root = await rootFolderId(page)
  const name = `${unique('find')}.xlsx`
  await putFile(page, root, name, readFileSync('resources/e2e/fixtures/sort-records.xlsx'), 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet')
  const listing = await page.request.get(`/files/folders/${root}/children`, { headers: { Accept: 'application/json' } })
  expect(listing.ok()).toBe(true)
  const { entries }: { entries: { id: number; name: string }[] } = await listing.json()
  const file = entries.find((entry) => entry.name === name)
  if (!file) throw new Error('Uploaded workbook was not listed')
  await page.goto(`/office/${file.id}?core=1`)
  const cell = (row: number, col: number) => page.locator(`[data-cell="${row}:${col}"]`)
  await expect(cell(1, 2)).toHaveText('A-low', { timeout: 90_000 })

  await cell(1, 2).click()
  await page.keyboard.press('ControlOrMeta+h')
  const panel = page.getByTestId('grid-find-panel')
  await panel.getByLabel('Find', { exact: true }).fill('-low')
  await panel.getByLabel('Find', { exact: true }).press('Enter')
  await expect(panel.getByRole('status')).toHaveText('2 matches')
  await panel.getByLabel('Replace with').fill('-reviewed')
  const saved = page.waitForResponse((response) =>
    new URL(response.url()).pathname === `/office/${file.id}/bytes` && response.request().method() === 'PUT')
  await panel.getByRole('button', { name: 'Replace all', exact: true }).click()
  await expect(panel.getByRole('status')).toHaveText('2 replaced')
  expect((await saved).ok()).toBe(true)
  await page.reload()
  await expect(cell(1, 2)).toHaveText('A-reviewed', { timeout: 90_000 })
  await expect(cell(0, 0)).toHaveText('Team')
  await expect(cell(1, 3)).toHaveText('fixed-1')
})
