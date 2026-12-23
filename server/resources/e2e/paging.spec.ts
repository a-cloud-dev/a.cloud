import { expect, test, type Page } from '@playwright/test'
import { makeFolder, putFile, rootFolderId, row, signIn, unique } from './helpers'

test.use({ locale: 'en-US' })
test.setTimeout(120_000)
test.describe.configure({ mode: 'serial' })

const COUNT = 1200

let seeded: string | null = null

async function seedBigFolder(page: Page): Promise<string> {
  if (seeded !== null) {
    await page.goto('/files')
    await row(page, seeded).dblclick()
    await expect(page.getByRole('navigation', { name: 'Folder path' }).locator('[aria-current="page"]').filter({ hasText: seeded })).toBeVisible()
    return seeded
  }
  const name = unique('Big')
  seeded = name
  const parent = await rootFolderId(page)
  const folder = await makeFolder(page, parent, name)
  const names = Array.from({ length: COUNT - 4 }, (_, index) => `f${String(index).padStart(5, '0')}.txt`)
  for (let start = 0; start < names.length; start += 16) {
    await Promise.all(names.slice(start, start + 16).map((file) => putFile(page, folder, file, 'x')))
  }
  for (let index = 0; index < 4; index += 1) await putFile(page, folder, `zz-report-${index}.pdf`, '%PDF-1.4', 'application/pdf')
  await page.goto('/files')
  await row(page, name).dblclick()
  await expect(page.getByRole('navigation', { name: 'Folder path' }).locator('[aria-current="page"]').filter({ hasText: name })).toBeVisible()
  return name
}

async function scrollTo(page: Page, name: string): Promise<void> {
  await page.mouse.move(700, 500)
  await expect
    .poll(
      async () => {
        if (await row(page, name).isVisible()) return true
        await page.mouse.wheel(0, 6000)
        return false
      },
      { timeout: 60_000, intervals: [150] },
    )
    .toBe(true)
}

test.beforeAll(async ({ browser }) => {
  test.setTimeout(900_000)
  const context = await browser.newContext({ baseURL: process.env.E2E_BASE_URL ?? `http://localhost:${process.env.E2E_PORT ?? '4020'}`, locale: 'en-US' })
  const page = await context.newPage()
  await signIn(page)
  await seedBigFolder(page)
  await context.close()
})

test.beforeEach(async ({ page }) => {
  await signIn(page)
})

test('a filter asks the server and finds files that are not on the first page', async ({ page }) => {
  await seedBigFolder(page)
  await expect(row(page, 'zz-report-0.pdf')).toHaveCount(0)
  await page.getByRole('button', { name: 'Type' }).click()
  await page.getByRole('menuitemcheckbox', { name: 'PDFs' }).click()
  await expect(row(page, 'zz-report-0.pdf')).toBeVisible()
  await expect(row(page, 'f00000.txt')).toHaveCount(0)
  await page.getByRole('button', { name: /Reset|Clear/ }).click()
  await expect(row(page, 'f00000.txt')).toBeVisible()
})

test('rename, star and delete on a later page show at once and stay right', async ({ page }) => {
  await seedBigFolder(page)
  await scrollTo(page, 'zz-report-3.pdf')
  await row(page, 'zz-report-3.pdf').click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Rename' }).click()
  await page.getByRole('textbox', { name: 'Name' }).fill('renamed-late.pdf')
  await page.keyboard.press('Enter')
  await expect(row(page, 'renamed-late.pdf')).toBeVisible()
  await expect(row(page, 'zz-report-3.pdf')).toHaveCount(0)

  await row(page, 'zz-report-2.pdf').click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Move to trash' }).click()
  await expect(row(page, 'zz-report-2.pdf')).toHaveCount(0)

  await row(page, 'zz-report-1.pdf').click({ button: 'right' })
  await page.getByRole('menuitem', { name: /Add to starred|Star/ }).click()
  await expect(row(page, 'zz-report-1.pdf')).toBeVisible()

  await page.reload()
  await scrollTo(page, 'renamed-late.pdf')
  await expect(row(page, 'zz-report-3.pdf')).toHaveCount(0)
  await expect(row(page, 'zz-report-2.pdf')).toHaveCount(0)
  await expect(row(page, 'zz-report-1.pdf')).toBeVisible()
})
