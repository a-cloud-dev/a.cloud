import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

test.use({ viewport: { width: 375, height: 740 } })

const start = async (page: Page, shape: string) => {
  await enter(page)
  await page.goto(`/apps/easel/outside?shape=${shape}`)
}

const gear = (page: Page) => page.getByRole('button', { name: 'Easel settings' })

for (const shape of ['mail', 'crowded'])
  test(`on a phone the settings of an app stand at the foot of its side bar: ${shape}`, async ({ page }) => {
    await start(page, shape)
    await page.getByRole('button', { name: 'Main menu' }).click()
    const drawer = page.getByRole('dialog', { name: 'Easel' })
    const foot = await drawer.getByRole('button', { name: 'Easel settings' }).boundingBox()
    expect((foot?.y ?? 0) + (foot?.height ?? 0)).toBeGreaterThan(690)
    await gear(page).click()
    await expect(page.getByRole('dialog', { name: 'Post settings' })).toBeVisible()
    await expect(drawer).toHaveCount(0)
  })

test('a page with a way back has them in the menu of the person', async ({ page }) => {
  await start(page, 'inside')
  await expect(page.getByRole('button', { name: 'All mail' })).toBeVisible()
  await page.getByRole('button', { name: /^Account of/ }).click()
  await page.getByRole('menuitem', { name: 'Easel settings' }).click()
  await expect(page.getByRole('dialog', { name: 'Post settings' })).toBeVisible()
})
