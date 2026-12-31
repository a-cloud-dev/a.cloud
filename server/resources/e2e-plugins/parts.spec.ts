import AxeBuilder from '@axe-core/playwright'
import { expect, test } from '@playwright/test'
import { settled } from '../e2e/support/moments.ts'
import { enter, requestLog } from './shell.ts'

const shots = process.env.SHOTS_DIR ?? 'test-results/shots'

const PIXEL = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==', 'base64')

test.beforeEach(async ({ page }) => {
  await enter(page)
  await page.goto('/apps/showcase/parts')
  await expect(page.getByRole('heading', { name: 'Parts', level: 1 })).toBeVisible()
})

test('a call answers without loading the page, and state survives a reload', async ({ page }) => {
  await page.getByRole('button', { name: 'Ask for the total' }).click()
  await expect(page.getByRole('list', { name: 'Total' })).toContainText('2')
  await page.getByRole('button', { name: 'Count', exact: true }).click()
  await page.locator('body').press('b')
  await expect(page.getByText('2 counted')).toBeVisible()
  await page.reload()
  await expect(page.getByText('2 counted')).toBeVisible()
})

test('a file is uploaded before the visit and shown by its key', async ({ page }) => {
  await expect(page.getByRole('button', { name: 'Attach' })).toBeDisabled()
  await page.getByRole('group', { name: 'Pictures' }).locator('input[type=file]').setInputFiles({ name: 'dot.png', mimeType: 'image/png', buffer: PIXEL })
  await page.getByRole('button', { name: 'Attach' }).click()
  const picture = page.getByRole('img', { name: 'Picture dot.png' })
  await expect(picture).toHaveAttribute('src', /^\/apps\/showcase\/files\/u1$/)
  await expect(page.getByRole('link', { name: 'Download dot.png' })).toHaveAttribute('href', '/apps/showcase/files/u1')
})

test('a lazy part loads when it comes into view, a popover opens at its button', async ({ page }) => {
  await expect(page.getByRole('list', { name: 'Comments' })).toHaveCount(0)
  expect((await requestLog(page)).filter((line) => line.includes('/parts'))).toHaveLength(1)
  await page.getByText('Row 30').scrollIntoViewIfNeeded()
  await page.mouse.wheel(0, 2000)
  await expect(page.getByRole('list', { name: 'Comments' })).toContainText('Looks good')
  await page.getByRole('button', { name: 'Details' }).focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog', { name: 'Details' })).toContainText('Inside the popover')
  await page.keyboard.press('Escape')
  await expect(page.getByRole('button', { name: 'Details' })).toBeFocused()
})

for (const scheme of ['light', 'dark'] as const) {
  for (const width of [375, 1440]) {
    test(`no axe findings on the new parts, ${scheme} at ${width}`, async ({ page }, info) => {
      await page.emulateMedia({ colorScheme: scheme, reducedMotion: 'reduce' })
      await page.setViewportSize({ width, height: 800 })
      await page.getByRole('group', { name: 'Pictures' }).locator('input[type=file]').setInputFiles({ name: 'dot.png', mimeType: 'image/png', buffer: PIXEL })
      await page.getByRole('button', { name: 'Attach' }).click()
      await expect(page.getByRole('img', { name: 'Picture dot.png' })).toBeVisible()
      await page.getByRole('button', { name: 'Details' }).click()
      await expect(page.getByRole('dialog')).toBeVisible()
      await settled(page)
      const found = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa']).analyze()
      expect(found.violations.map((violation) => `${violation.id}: ${violation.nodes.map((node) => node.target.join(' ')).join(', ')}`)).toEqual([])
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width)
      await page.screenshot({ path: `${shots}/${info.project.name}-parts-${scheme}-${width}.png` })
    })
  }
}
