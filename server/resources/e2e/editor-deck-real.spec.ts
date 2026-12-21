import { readFileSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { putFile, rootFolderId, signIn, unique } from './helpers'

const CORPUS = '../crates/office/tests/corpus/pptx/font-color.pptx'
const PPTX = 'application/vnd.openxmlformats-officedocument.presentationml.presentation'
const SHOTS = 'tests/screenshots/editor/presentation'

async function upload(page: Page): Promise<number> {
  await signIn(page)
  const root = await rootFolderId(page)
  const name = `${unique('deck')}.pptx`
  await putFile(page, root, name, readFileSync(CORPUS), PPTX)
  const listing = await page.request.get(`/files/folders/${root}/children`, { headers: { Accept: 'application/json' } })
  const body: { entries: { id: number; name: string }[] } = await listing.json()
  const found = body.entries.find((entry) => entry.name === name)
  if (!found) throw new Error('uploaded file not listed')
  return found.id
}

test('a deck opens through /office/{id}?core=1, a new slide is saved through PUT /office/{id}/bytes and is there after a reload', async ({ page }) => {
  const id = await upload(page)
  await page.goto(`/office/${id}?core=1`)
  await expect(page.getByTestId('engine-editor')).toBeVisible({ timeout: 90_000 })
  await expect(page.getByTestId('slide-rail')).toBeVisible()
  const slides = await page.locator('[data-testid^=slide-thumb-]').count()
  expect(slides).toBeGreaterThan(0)
  const rail = page.getByTestId('slide-rail')
  const add = rail.getByRole('button', { name: 'New slide', exact: true })
  const [saved] = await Promise.all([
    page.waitForResponse((response) =>
      new URL(response.url()).pathname === `/office/${id}/bytes` && response.request().method() === 'PUT'),
    add.click(),
  ])
  expect(saved.ok()).toBe(true)
  await expect(page.locator('[data-testid^=slide-thumb-]')).toHaveCount(slides + 1)
  await page.screenshot({ path: `${SHOTS}/presentation-real-1440.png` })
  await page.reload()
  await expect(page.locator('[data-testid^=slide-thumb-]')).toHaveCount(slides + 1, { timeout: 90_000 })
})

test('keyboard navigation keeps slide focus and canvas selection in sync', async ({ page }) => {
  const id = await upload(page)
  await page.goto(`/office/${id}?core=1`)
  const first = page.getByTestId('slide-thumb-0')
  await expect(first).toBeVisible({ timeout: 90_000 })
  await page.getByTestId('slide-rail').getByRole('button', { name: 'New slide', exact: true }).click()
  const second = page.getByTestId('slide-thumb-1')
  await first.click()
  await first.press('ArrowDown')
  await expect(second).toBeFocused()
  await expect(second).toHaveAttribute('aria-current', 'true')
  await expect(first).toHaveAttribute('tabindex', '-1')
  await second.press('Home')
  await expect(first).toBeFocused()
  await expect(first).toHaveAttribute('aria-current', 'true')
})
