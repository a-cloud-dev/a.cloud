import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { putFile, row, seedWorkspace, signIn } from './helpers'

test('Drive stores a native Word comment and the Review pane reopens it', async ({ page }, testInfo) => {
  test.skip(process.env.E2E_REAL !== '1', 'Requires a real a.cloud server and Word WASM')
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'Word comments')
  const folder = `/files/folders/${folderId}`
  const file = 'Review draft.docx'
  await putFile(page, folderId, file, readFileSync('../crates/office/tests/corpus/docx/lo-report.docx'), 'application/vnd.openxmlformats-officedocument.wordprocessingml.document')
  await page.goto(folder)
  const open = async () => {
    await row(page, /Review draft\.docx/).getByRole('button', { name: file, exact: true }).click()
    await expect(page).toHaveURL(/\/office\/\d+(?:\?.*)?$/)
    await expect(page.getByTestId('engine-editor')).toBeVisible({ timeout: 90_000 })
  }
  await open()
  const office = new URL(page.url()).pathname
  await page.locator('[data-strip]').first().waitFor()
  const frame = await page.getByTestId('engine-page').first().boundingBox()
  if (!frame) throw new Error('no page frame')
  await page.mouse.click(frame.x + 90, frame.y + 100)
  await page.keyboard.press('Home')
  await page.keyboard.press('Shift+End')
  await expect(page.getByTestId('engine-selection').first()).toBeVisible()
  await page.getByRole('tab', { name: 'Review', exact: true }).click()
  await page.getByRole('button', { name: 'New Comment', exact: true }).click()
  const comment = 'Please check the wording.'
  await page.getByRole('textbox', { name: 'Write a comment' }).fill(comment)
  const [saved] = await Promise.all([
    page.waitForResponse((response) =>
      new URL(response.url()).pathname === `${office}/bytes` && response.request().method() === 'PUT',
      { timeout: 30_000 },
    ),
    page.getByRole('button', { name: 'Post comment', exact: true }).click(),
  ])
  expect(saved.ok()).toBe(true)
  const response = await page.request.get(`/files/${office.split('/').pop()}/content`)
  expect(response.ok()).toBe(true)
  const path = testInfo.outputPath('word-comments.docx')
  writeFileSync(path, await response.body())
  expect(execFileSync('unzip', ['-p', path, 'word/comments.xml'], { encoding: 'utf8' })).toContain(comment)
  expect(execFileSync('unzip', ['-p', path, 'word/document.xml'], { encoding: 'utf8' })).toContain('<w:commentRangeStart')
  await page.getByRole('button', { name: 'Back to Files' }).click()
  await expect(page).toHaveURL((url) => url.pathname === folder)
  await open()
  await page.getByRole('tab', { name: 'Review', exact: true }).click()
  await page.getByRole('button', { name: 'Show Comments', exact: true }).click()
  await expect(page.getByText(comment, { exact: true })).toBeVisible()
})
