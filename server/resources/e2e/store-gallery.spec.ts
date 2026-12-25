import { expect, test, type Page } from '@playwright/test'
import { signIn } from './helpers'
import { openShelf, shoot as shootAt, type Shelf } from './support/shelf'

test.use({ actionTimeout: 30_000 })
test.skip(process.env.E2E_REAL !== '1', 'needs the real server')

let shelf: Shelf

test.beforeAll(async () => {
  test.setTimeout(600_000)
  shelf = await openShelf('Gallery fixtures', 'component_http::store_gallery::writes')
})

test.afterAll(() => shelf.close())

const shoot = (page: Page, name: string) => shootAt(page, (file) => test.info().outputPath(file), name)

test('the pictures of an app scroll in one row and open large', async ({ page }) => {
  test.setTimeout(300_000)
  await signIn(page)
  await shelf.add(page)

  await page.goto('/store/apps/desk-lamps')
  const gallery = page.getByRole('group', { name: 'Screenshots' })
  const opener = gallery.getByRole('button', { name: 'Open picture 1 of 4' })
  await expect(opener).toBeVisible()
  await expect(gallery.getByRole('button', { name: 'Next picture' })).toBeVisible()
  await expect(gallery.getByRole('button', { name: 'Previous picture' })).toHaveCount(0)
  await shoot(page, 'several')

  await gallery.getByRole('button', { name: 'Next picture' }).click()
  await expect(gallery.getByRole('button', { name: 'Previous picture' })).toBeVisible()

  await opener.focus()
  await page.keyboard.press('ArrowRight')
  await expect(gallery.getByRole('button', { name: 'Open picture 2 of 4' })).toBeFocused()
  await page.keyboard.press('Enter')
  const large = page.getByRole('dialog')
  await expect(large.getByRole('img')).toBeVisible()
  await page.keyboard.press('ArrowRight')
  await shoot(page, 'open')
  await page.keyboard.press('Escape')
  await expect(large).toHaveCount(0)

  await page.goto('/store/apps/one-picture')
  await expect(gallery.getByRole('button', { name: 'Open picture 1 of 1' })).toBeVisible()
  await expect(gallery.getByRole('button', { name: 'Next picture' })).toHaveCount(0)
  await shoot(page, 'single')
})
