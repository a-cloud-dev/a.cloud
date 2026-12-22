import { expect, test } from '@playwright/test'
import { row, seedWorkspace, signIn } from './helpers'

for (const layout of ['list', 'grid']) {
  test(`the ${layout} menu trashes only its target and offers undo`, async ({ page }) => {
    await signIn(page)
    const { folderId } = await seedWorkspace(page, 'Actions')
    await page.goto(`/files/folders/${folderId}`)
    if (layout === 'grid') await page.getByRole('button', { name: 'Grid layout' }).click()
    const select = page.getByRole('checkbox', { name: 'Select notes.txt' })
    await select.check()
    await expect(select).toBeChecked()
    const target = layout === 'list' ? row(page, /budget\.csv/) : page.getByRole('gridcell', { name: /budget\.csv/ })
    await target.getByRole('button', { name: 'More actions' }).click()
    await page.getByRole('menuitem', { name: /Move to trash/ }).click()
    await expect(target).toHaveCount(0)
    await expect(select).toBeVisible()
    await page.getByRole('button', { name: 'Undo' }).click()
    await expect(target).toBeVisible()
  })
}
