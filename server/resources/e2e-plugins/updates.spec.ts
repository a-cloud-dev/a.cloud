import { expect, test, type Page } from '@playwright/test'
import { enter, requestLog } from './shell.ts'

test.beforeEach(async ({ page }) => {
  await enter(page)
})

const update = (page: Page) => page.request.post('/__mock/plugins/update')

test('a page takes the update as soon as nothing on it is unsaved any more', async ({ page }) => {
  const editions = async () => new Set((await requestLog(page)).filter((line) => line.includes('/showcase/bundle/'))).size
  await page.goto('/apps/showcase/answer')
  await page.getByLabel('Your answer').fill('Yes, at eight')
  expect(await editions()).toBe(1)

  await update(page)
  await page.getByRole('button', { name: 'Send' }).click()

  await expect(page.getByText('Sent Yes, at eight')).toBeVisible()
  await expect.poll(editions).toBe(2)
  await page.getByLabel('Your answer').fill('And bring the oars')
  await page.getByRole('button', { name: 'Send' }).click()
  await expect(page.getByText('Sent Yes, at eight, And bring the oars')).toBeVisible()
})
