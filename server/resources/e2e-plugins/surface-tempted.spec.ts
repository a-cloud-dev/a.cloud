import { expect, test } from '@playwright/test'
import { clickIsOver, tellsWithoutLooking } from './activation.ts'
import { enter } from './shell.ts'

test.use({ trace: 'off' })

test('a surface that rewrites Function.prototype.call, which also stops the trace recorder, opens nothing and holds no port', async ({ page, context }) => {
  await tellsWithoutLooking(page)
  await enter(page)
  await page.goto('/apps/easel')
  await expect(page.frameLocator('iframe[title="Drawing"]').getByRole('heading', { name: 'Editing A letter' })).toBeVisible()
  await clickIsOver(page)
  await page.getByRole('button', { name: 'Tempt the drawing' }).click()
  await expect(page.getByText(/^refused "only right after/)).toBeVisible()
  await expect(page.getByText('held "nothing"')).toBeVisible()
  expect(context.pages()).toHaveLength(1)
})
