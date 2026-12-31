import { expect, test } from './fixtures'
import { row, seedWorkspace, signIn } from './helpers'

test.use({ viewport: { width: 390, height: 844 }, hasTouch: true })

test('on a phone: browse, open a file, select and trash with undo', async ({ page }) => {
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'Phone')
  await page.goto(`/files/folders/${folderId}`)
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)
  await row(page, /notes\.txt/).click({ button: 'right' })
  await expect(page.getByRole('menuitem', { name: 'Move to trash' })).toBeVisible()
  await page.getByRole('menuitem', { name: 'Move to trash' }).click()
  await expect(row(page, /notes\.txt/)).toHaveCount(0)
  await page.getByRole('button', { name: 'Undo' }).click()
  await expect(row(page, /notes\.txt/)).toBeVisible()
  await page.getByRole('radio', { name: 'Grid layout' }).click()
  await expect(page.getByRole('gridcell', { name: /photo\.png/ })).toBeVisible()
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)
})

test('on a phone the sort menu replaces the column headers', async ({ page }) => {
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'PhoneSort')
  await page.goto(`/files/folders/${folderId}`)
  await expect(page.getByRole('columnheader')).toHaveCount(0)
  await page.getByRole('button', { name: 'Name', exact: true }).click()
  await page.getByRole('menuitemcheckbox', { name: 'File size' }).click()
  await expect(page).toHaveURL(/sort=size/)
})

test('on a phone every control of a registry is on the screen', async ({ page }) => {
  await signIn(page)
  await page.goto('/admin/store')
  await page.getByRole('tab', { name: /^Registries/ }).click()
  await expect(page.getByRole('button', { name: /^More for / }).first()).toBeInViewport({ ratio: 1 })
  await expect(page.getByRole('button', { name: 'Add registry' })).toBeInViewport({ ratio: 1 })
})
