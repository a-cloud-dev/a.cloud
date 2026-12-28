import { expect, test } from '@playwright/test'
import { enter } from './shell.ts'

for (const width of [1200, 375])
  test(`one person is chosen in a property on the press, and another takes their place, on ${width} pixels`, async ({ page }) => {
    await page.setViewportSize({ width, height: 740 })
    await enter(page)
    await page.goto('/apps/easel/assignee')
    const field = page.getByRole('combobox', { name: 'Assignee' })
    const options = page.getByRole('option')
    await field.click()
    await expect(options).toHaveText([/^Pia Nord/, /^Lea Berg/, /^Leon Falk/])
    await options.nth(1).click()
    await expect(options).toHaveCount(0)
    const chosen = page.getByRole('button', { name: 'Lea Berg, lea@example.com', exact: true })
    await expect(chosen).toBeVisible()

    await chosen.click()
    await expect(options).toHaveText([/^Pia Nord/, /^Leon Falk/])
    await page.keyboard.type('leo')
    await expect(options).toHaveText([/^Leon Falk/])
    await page.keyboard.press('Enter')
    await expect(page.getByRole('button', { name: 'Leon Falk, leon@example.com', exact: true })).toBeVisible()
    await expect(chosen).toHaveCount(0)

    const label = page.locator('label', { hasText: 'Assignee' })
    expect((await label.boundingBox())?.width).toBeLessThanOrEqual(1)
  })
