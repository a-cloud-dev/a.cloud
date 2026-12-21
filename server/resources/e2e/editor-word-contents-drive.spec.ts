import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { expect, test, type Page, type TestInfo } from '@playwright/test'
import { putFile, row, seedWorkspace, signIn } from './helpers'

const DOCX = 'application/vnd.openxmlformats-officedocument.wordprocessingml.document'
const FILE = 'Quarterly report.docx'
const SOURCE = '../crates/office/tests/corpus/docx/lo-report.docx'

async function openWordFromDrive(page: Page): Promise<string> {
  await row(page, /Quarterly report\.docx/).getByRole('button', { name: FILE, exact: true }).click()
  await expect(page).toHaveURL(/\/office\/\d+(?:\?.*)?$/)
  await expect(page.getByTestId('engine-editor')).toBeVisible({ timeout: 90_000 })
  return new URL(page.url()).pathname
}

async function changeContents(page: Page, office: string, title: string, levels: string, pageNumbers: boolean, hyperlinks: boolean) {
  await page.getByRole('tab', { name: 'References', exact: true }).click()
  await page.getByRole('button', { name: 'Table of Contents', exact: true }).click()
  const label = page.getByRole('textbox', { name: 'Title', exact: true })
  await label.fill(title)
  await page.getByRole('button', { name: 'Heading levels' }).click()
  await page.getByRole('menuitem', { name: levels, exact: true }).click()
  await page.getByRole('checkbox', { name: 'Show page numbers' }).setChecked(pageNumbers)
  await page.getByRole('checkbox', { name: 'Link entries to headings' }).setChecked(hyperlinks)
  const [saved] = await Promise.all([
    page.waitForResponse((response) =>
      new URL(response.url()).pathname === `${office}/bytes` && response.request().method() === 'PUT',
      { timeout: 30_000 },
    ),
    page.getByRole('button', { name: 'Insert or replace', exact: true }).click(),
  ])
  expect(saved.ok()).toBe(true)
  await expect(label).toHaveCount(0)
}

async function xmlOf(page: Page, office: string, testInfo: TestInfo, tag: string) {
  const id = office.split('/').pop()
  const response = await page.request.get(`/files/${id}/content`)
  expect(response.ok()).toBe(true)
  const file = testInfo.outputPath(`${tag}.docx`)
  writeFileSync(file, await response.body())
  return execFileSync('unzip', ['-p', file, 'word/document.xml'], { encoding: 'utf8' })
}

test('Drive stores and reopens one configurable native Word table of contents', async ({ page }, testInfo) => {
  test.skip(process.env.E2E_REAL !== '1', 'Requires a real a.cloud server and Word WASM')
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'Word contents')
  const folder = `/files/folders/${folderId}`
  await putFile(page, folderId, FILE, readFileSync(SOURCE), DOCX)
  await page.goto(folder)
  const office = await openWordFromDrive(page)
  await changeContents(page, office, 'Quarterly navigation', '2', false, true)
  const inserted = await xmlOf(page, office, testInfo, 'toc-inserted')
  expect(inserted).toContain('Quarterly navigation')
  expect(inserted).toMatch(/TOC\s+\\o[^<]*1-2[^<]*\\h[^<]*\\n/)

  await page.getByRole('button', { name: 'Back to Files' }).click()
  await expect(page).toHaveURL((url) => url.pathname === folder)
  expect(await openWordFromDrive(page)).toBe(office)
  await changeContents(page, office, 'Final navigation', '1', true, false)
  const replaced = await xmlOf(page, office, testInfo, 'toc-replaced')
  expect(replaced).toContain('Final navigation')
  expect(replaced).not.toContain('Quarterly navigation')
  expect(replaced).toContain('Quarterly report')
  expect(replaced.match(/TOC\s+\\o/g)).toHaveLength(1)
  expect(replaced).toMatch(/TOC\s+\\o[^<]*1-1/)
  expect(replaced).not.toMatch(/TOC[^<]*\\[hn]/)
})
