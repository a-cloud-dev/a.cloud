import { expect, test } from '@playwright/test'
import { enter } from './shell.ts'

const WORD = 'Harbourmaster'.repeat(16)

test.beforeEach(({ page }) => enter(page))

test('a title of any length is shown whole, and a chosen word wider than the field is shortened inside it', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 800 })
  await page.goto('/apps/showcase/echo')
  const title = page.getByRole('textbox', { name: 'Heading' })
  await title.fill(WORD)

  const field = page.getByRole('button', { name: `Tags ${WORD}` })
  await expect(field).toBeVisible()
  expect(await title.evaluate((one) => one.scrollHeight - one.clientHeight)).toBeLessThanOrEqual(0)
  const right = (locator: typeof field) => locator.evaluate((one) => one.getBoundingClientRect().right)
  expect(await right(field)).toBeLessThanOrEqual(375)
  expect(await right(field.getByText(WORD))).toBeLessThanOrEqual(await right(field))
})
