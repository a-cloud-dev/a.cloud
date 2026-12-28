import { expect, test } from '@playwright/test'
import { enter } from './shell.ts'

for (const width of [1200, 375])
  test(`people are offered after @ in a small text field, on ${width} pixels`, async ({ page }) => {
    await page.setViewportSize({ width, height: 740 })
    await enter(page)
    await page.goto('/apps/easel/comment')
    const field = page.getByRole('textbox', { name: 'Comment' })
    await field.click()
    await page.keyboard.type('Ask @le')
    await expect(page.getByRole('option')).toHaveText(['Lea Berg', 'Leon Falk'])
    await page.keyboard.press('ArrowDown')
    await page.keyboard.press('Enter')
    await expect(page.getByRole('option')).toHaveCount(0)
    await page.keyboard.type('soon')
    await expect(field).toContainText(/Ask @?Leon Falk\s*soon/)
    await expect(page.getByText('"userId":2')).toBeVisible()
  })
