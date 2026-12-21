import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test, type Browser, type Page } from '@playwright/test'
import { putFile, rootFolderId, signIn, unique } from './helpers'

const CORPUS = 'resources/e2e/fixtures/budget.xlsx'
const XLSX = 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'
const SHOTS = 'tests/screenshots/editor/spreadsheet'

async function upload(page: Page): Promise<number> {
  await signIn(page)
  const root = await rootFolderId(page)
  const name = `${unique('sheet')}.xlsx`
  await putFile(page, root, name, readFileSync(CORPUS), XLSX)
  const listing = await page.request.get(`/files/folders/${root}/children`, { headers: { Accept: 'application/json' } })
  const body: { entries: { id: number; name: string }[] } = await listing.json()
  const found = body.entries.find((entry) => entry.name === name)
  if (!found) throw new Error('uploaded file not listed')
  return found.id
}

async function cell(page: Page, row: number, col: number): Promise<string> {
  return (await page.locator(`[data-cell="${row}:${col}"]`).textContent()) ?? ''
}

async function sharedStrings(page: Page, id: number): Promise<string> {
  const response = await page.request.get(`/files/${id}/content`)
  expect(response.ok()).toBe(true)
  const file = join(mkdtempSync(join(tmpdir(), 'sheet-e2e-')), 'saved.xlsx')
  writeFileSync(file, await response.body())
  return execFileSync('unzip', ['-p', file, 'xl/sharedStrings.xml'], { maxBuffer: 64 * 1024 * 1024 }).toString()
}

test('a workbook opens through /office/{id}?core=1, a typed cell is saved through PUT /office/{id}/bytes and is in the stored file', async ({ page }) => {
  const id = await upload(page)
  await page.goto(`/office/${id}?core=1`)
  await expect(page.getByTestId('engine-editor')).toBeVisible({ timeout: 90_000 })
  await expect(page.getByTestId('grid')).toBeVisible()
  await expect(page.getByTestId('sheet-tab-0')).toBeVisible()
  const column = await page.locator('[data-column="7"]').boundingBox()
  const row = await page.locator('[data-row="14"]').boundingBox()
  if (!column || !row) throw new Error('cell is not on screen')
  await page.mouse.click(column.x + 10, row.y + 8)
  await page.keyboard.type('saved through the server')
  await page.keyboard.press('Enter')
  await page.screenshot({ path: `${SHOTS}/spreadsheet-real-1440.png` })
  await expect.poll(async () => sharedStrings(page, id), { timeout: 30_000 }).toContain('saved through the server')
  await page.reload()
  await expect(page.getByTestId('grid')).toBeVisible({ timeout: 90_000 })
  await expect.poll(async () => (await page.locator('[data-cell]').allTextContents()).join('|')).toContain('saved through the server')
  expect(await cell(page, 0, 0)).not.toBeUndefined()
})

async function openBudget(page: Page): Promise<void> {
  const id = await upload(page)
  await page.goto(`/office/${id}?core=1`)
  await expect(page.getByTestId('grid')).toBeVisible({ timeout: 90_000 })
  await expect(page.locator('[data-cell]').first()).toBeVisible()
}

test('the budget opens with its formatting and a frozen header, the formula row edits and the function picker inserts', async ({ page }) => {
  await openBudget(page)
  await expect(page.getByTestId('grid-freeze-rows')).toBeVisible()
  await expect.poll(() => cell(page, 1, 5)).toContain('17,000')
  await page.getByTestId('name-box').fill('F10')
  await page.getByTestId('name-box').press('Enter')
  await expect(page.getByTestId('formula-input')).toHaveValue('=SUM(F2:F9)')
  await page.getByTestId('formula-input').fill('=SUM(F2:F5)')
  await expect(page.getByTestId('formula-accept')).toBeEnabled()
  await page.getByTestId('formula-cancel').click()
  await expect(page.getByTestId('formula-input')).toHaveValue('=SUM(F2:F9)')
  await page.getByTestId('function-picker').click()
  await page.getByRole('option', { name: /^AVERAGE(?!IF)/ }).click()
  await expect(page.getByTestId('formula-input')).toHaveValue('=AVERAGE(')
  await page.getByTestId('formula-input').fill('=AVERAGE(F2:F5)')
  await page.getByTestId('formula-accept').click()
  await expect.poll(() => cell(page, 9, 5)).toContain('$')
})

test('screenshots of the real page in german at 1440 light, 1440 dark and 390, and the formula row while editing', async ({ browser }) => {
  const context = await browser.newContext({ storageState: 'resources/e2e/.auth/admin.json', locale: 'de-DE', viewport: { width: 1440, height: 900 } })
  const page = await context.newPage()
  await openBudget(page)
  await page.screenshot({ path: `${SHOTS}/spreadsheet-1440-de-light.png` })
  await page.getByTestId('name-box').fill('F2')
  await page.getByTestId('name-box').press('Enter')
  await expect(page.getByTestId('name-box')).toHaveValue('F2')
  await page.getByTestId('formula-input').fill('=SUM(B2:E2)*2')
  await page.getByTestId('formula-bar').screenshot({ path: `${SHOTS}/spreadsheet-formula-row-de.png` })
  await page.getByTestId('formula-cancel').click()
  await page.emulateMedia({ colorScheme: 'dark' })
  await page.screenshot({ path: `${SHOTS}/spreadsheet-1440-de-dark.png` })
  await page.emulateMedia({ colorScheme: 'light' })
  await page.setViewportSize({ width: 390, height: 844 })
  await page.screenshot({ path: `${SHOTS}/spreadsheet-390-de.png` })
  await context.close()
})

async function openFile(browser: Browser, id: number): Promise<Page> {
  const context = await browser.newContext({ storageState: 'resources/e2e/.auth/admin.json', viewport: { width: 1440, height: 900 } })
  const page = await context.newPage()
  await page.goto(`/office/${id}?core=1`)
  await expect(page.getByTestId('grid')).toBeVisible({ timeout: 90_000 })
  await expect(page.locator('[data-cell]').first()).toBeVisible()
  return page
}

async function typeInto(page: Page, reference: string, text: string): Promise<void> {
  await page.getByTestId('name-box').fill(reference)
  await page.getByTestId('name-box').press('Enter')
  await expect(page.getByTestId('name-box')).toHaveValue(reference)
  await page.getByTestId('formula-input').fill(text)
  await page.getByTestId('formula-input').press('Enter')
}

async function column(page: Page, col: number): Promise<string[]> {
  const cells = await page.locator('[data-cell]').evaluateAll((nodes, wanted) => nodes.filter((n) => n.getAttribute('data-cell')?.endsWith(`:${wanted}`)).map((n) => `${n.getAttribute('data-cell')?.split(':')[0]}=${n.textContent}`), col)
  return cells
}

test('two browsers edit one workbook: a typed cell reaches the other, a row inserted by one moves the cells of the other, and both end with the same stored file', async ({ browser, page }) => {
  const id = await upload(page)
  const a = await openFile(browser, id)
  const b = await openFile(browser, id)
  await typeInto(a, 'A12', 'typed by a')
  await expect.poll(() => column(b, 0), { timeout: 30_000 }).toContain('11=typed by a')
  await b.getByTestId('name-box').fill('A3')
  await b.getByTestId('name-box').press('Enter')
  await b.getByTestId('home.insertRows').click()
  await expect.poll(() => column(a, 0), { timeout: 30_000 }).toContain('12=typed by a')
  await expect.poll(() => column(a, 0)).toContain('3=Salaries')
  await typeInto(a, 'A14', 'after the insert')
  await expect.poll(() => column(b, 0), { timeout: 30_000 }).toContain('13=after the insert')

  await a.getByRole('button', { name: 'Back to Files' }).click()
  await expect(a).toHaveURL(/\/files(?:[/?#]|$)/, { timeout: 30_000 })
  await a.context().close()
  await b.context().close()
  const stored = await sharedStrings(page, id)
  expect(stored).toContain('typed by a')
  expect(stored).toContain('after the insert')

  const reopened = await openFile(browser, id)
  try {
    await expect.poll(() => column(reopened, 0)).toEqual(expect.arrayContaining([
      '3=Salaries',
      '12=typed by a',
      '13=after the insert',
    ]))
  } finally {
    await reopened.context().close()
  }
})
