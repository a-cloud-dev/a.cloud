import { expect, test, type Page } from '@playwright/test'
import { timePasses } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'

const surface = (page: Page) => page.locator('iframe[title="Letter"]').contentFrame()
const note = (page: Page) => surface(page).getByRole('note')

const LONGER_THAN_LEAVING_MS = 1200

test.beforeEach(async ({ page }) => {
  await page.clock.install()
  await enter(page)
  await page.goto('/apps/easel/staying')
  await surface(page).getByRole('textbox', { name: 'Letter' }).fill('Pier 4')
})

test('whoever stays after the question of the browser is told to the surface once', async ({ page }) => {
  const asked = page.waitForEvent('dialog')
  void page.close({ runBeforeUnload: true })
  const question = await asked
  expect(question.type()).toBe('beforeunload')
  await question.dismiss()
  await expect(note(page)).toHaveText('stayed 1')
  await timePasses(page, LONGER_THAN_LEAVING_MS)
  await expect(note(page)).toHaveText('stayed 1')

  const again = page.waitForEvent('dialog')
  void page.close({ runBeforeUnload: true })
  await (await again).dismiss()
  await expect(note(page)).toHaveText('stayed 2')
})

test('whoever stays after the question of a.cloud is told too', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 760 })
  await page.getByRole('link', { name: 'Files' }).first().click()
  await page.getByRole('dialog').getByRole('button', { name: 'Cancel' }).click()
  await expect(note(page)).toHaveText('stayed 1')
})
