import { expect, test } from './fixtures'
import { signIn } from './helpers'
import { crowd } from './support/crowd'

const STARRED = '/files/starred'
const LONGER_THAN_OTHER_MESSAGES_MS = 9000

test('a page without room says so, asks the same address again when told to, and not by itself', async ({ page }) => {
  await signIn(page)
  const { asked, leaves } = await crowd(page, STARRED)
  await page.goto(STARRED)
  await expect(page.getByRole('heading', { name: 'a.cloud is busy right now.' })).toBeVisible()
  const again = page.getByRole('button', { name: 'Try again' })
  await again.click()
  await expect.poll(() => asked.length).toBe(2)
  await expect(page.getByRole('link', { name: 'Go to my files' })).toBeVisible()
  await page.waitForTimeout(1500)
  expect(asked).toEqual(['GET', 'GET'])
  leaves()
  await again.click()
  await expect(page.getByRole('heading', { name: 'Starred', level: 1 })).toBeVisible()
})

test('a click that finds no room keeps the page and offers to try again until it opens', async ({ page }) => {
  await signIn(page)
  await page.goto('/files')
  const { asked, leaves } = await crowd(page, STARRED)
  const said = page.locator('[data-sonner-toast][data-removed="false"]').filter({ hasText: 'a.cloud is busy right now.' })
  const again = said.getByRole('button', { name: 'Try again' })
  await page.getByRole('link', { name: 'Starred' }).first().click()
  await expect(again).toHaveCount(1)
  await expect(page).toHaveURL(/\/files$/)
  await page.waitForTimeout(LONGER_THAN_OTHER_MESSAGES_MS)
  const before = asked.length
  await again.click()
  await expect.poll(() => asked.length).toBe(before + 1)
  await expect(again).toHaveCount(1)
  leaves()
  await again.click()
  await expect(page).toHaveURL(/\/files\/starred$/)
  await expect(page.getByRole('heading', { name: 'Starred', level: 1 })).toBeVisible()
})
