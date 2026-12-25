import { expect, test } from './fixtures'
import { seedWorkspace, signIn } from './helpers'

test.describe('phone', () => {
  test.use({ viewport: { width: 375, height: 812 } })

  test('bottom navigation, floating New button and compact rows', async ({ page }) => {
    await signIn(page)
    const { folderId } = await seedWorkspace(page, 'Phone')
    await page.goto(`/files/folders/${folderId}`)
    await expect(page.getByRole('navigation', { name: 'Primary navigation' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'New', exact: true }).last()).toBeVisible()
    await expect(page.getByRole('columnheader')).toHaveCount(0)
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)
    await page.getByRole('button', { name: 'Back' }).first().click()
    await expect(page).toHaveURL(/\/files$/)
    await page.getByRole('button', { name: 'Main menu' }).click()
    await expect(page.getByRole('link', { name: 'Trash' })).toBeVisible()
  })
})

test.describe('tablet', () => {
  test.use({ viewport: { width: 768, height: 1024 } })

  test('sidebar becomes a drawer', async ({ page }) => {
    await signIn(page)
    await expect(page.getByRole('link', { name: 'Trash' })).toBeHidden()
    await page.getByRole('button', { name: 'Main menu' }).click()
    await expect(page.getByRole('link', { name: 'Trash' })).toBeVisible()
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)
  })
})
