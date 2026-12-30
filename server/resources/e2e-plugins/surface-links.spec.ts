import { expect, test } from '@playwright/test'
import { enter } from './shell.ts'

test('an entry of a menu that leads somewhere opens in a tab of its own with a key, and here with a press', async ({ page, context }) => {
  await enter(page)
  await page.goto('/apps/easel/asking')
  const drawing = page.frameLocator('iframe[title="Drawing"]')
  const menu = drawing.getByRole('button', { name: 'Menu', exact: true })
  await expect(drawing.locator('output')).toContainText('only right after')
  const letter = page.getByRole('menuitem', { name: 'Open the letter' })
  await menu.click()
  const opened = context.waitForEvent('page')
  await letter.click({ modifiers: ['ControlOrMeta'] })
  const tab = await opened
  await expect(tab).toHaveURL(/\/apps\/easel\/long-letter$/)
  await tab.close()
  await expect(drawing.locator('output')).toHaveText('null')
  await menu.click()
  await letter.click()
  await expect(page).toHaveURL(/\/apps\/easel\/long-letter$/)
})
