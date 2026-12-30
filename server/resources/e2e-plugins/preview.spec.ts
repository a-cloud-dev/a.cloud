import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const SHEET = '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="260"><rect width="200" height="260" fill="#fff"/><rect x="20" y="24" width="110" height="14" fill="#4f5bd5"/><path d="M20 60h160M20 78h160M20 96h120M20 130h160M20 148h160M20 166h90" stroke="#9aa0a6" stroke-width="6"/></svg>'

async function pictures(page: Page): Promise<string[]> {
  const asked: string[] = []
  await page.route('**/files/*/thumbnail?*', async (route) => {
    const { pathname, search } = new URL(route.request().url())
    asked.push(pathname + search)
    await (Number(pathname.split('/')[2]) % 5 === 3 ? route.fulfill({ status: 404 }) : route.fulfill({ contentType: 'image/svg+xml', body: SHEET }))
  })
  await enter(page)
  await page.goto('/apps/easel/recent')
  return asked
}

test('a start page shows the pictures of files on tiles and the signs of documents in rows, and loads only what is in sight', async ({ page }) => {
  const asked = await pictures(page)
  const tiles = page.getByRole('list', { name: 'Recent' }).getByRole('listitem')
  await expect(tiles).toHaveCount(10)
  await expect(tiles.nth(0).locator('[data-slot="thumbnail"]')).toHaveJSProperty('naturalWidth', 200)
  await expect(tiles.nth(2).locator('[data-slot="thumbnail"]')).toHaveCount(0)
  await expect(tiles.nth(2).locator('[data-kind="slides"]')).toBeVisible()
  expect(asked).toContain('/files/1/thumbnail?size=256&v=a1')
  expect(asked).not.toContain('/files/1120/thumbnail?size=256&v=a1')

  const last = page.getByRole('list', { name: 'All' }).getByRole('listitem').last()
  await last.scrollIntoViewIfNeeded()
  await expect(last.locator('[data-kind]')).toBeVisible()
  expect(asked).not.toContain('/files/1120/thumbnail?size=256&v=a1')
})

test('a tile leads to the file, and its menu does not', async ({ page }) => {
  await pictures(page)
  await page.getByRole('button', { name: /Tide tables/ }).first().click()
  await expect(page.getByRole('menuitem', { name: 'Pin' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/\/recent$/)
  await page.getByRole('link', { name: /Tide tables/ }).first().click()
  await expect(page).toHaveURL(/\/answered\?file=1$/)
})
