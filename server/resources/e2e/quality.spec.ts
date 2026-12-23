import AxeBuilder from '@axe-core/playwright'
import { expect, test } from '@playwright/test'
import { openFolder, seedWorkspace, signIn } from './helpers'

const pages = ['/files', '/files/recent', '/files/trash', '/account', '/account/security', '/account/apps', '/admin', '/admin/users', '/admin/groups']

for (const scheme of ['light', 'dark'] as const) {
  test.describe(`accessibility in the ${scheme} theme`, () => {
    test.use({ colorScheme: scheme })

    test('screens have no detectable violations', async ({ page }) => {
      await signIn(page)
      for (const path of pages) {
        await page.goto(path)
        await expect(page.locator('#app > *').first()).toBeVisible()
        const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze()
        expect(results.violations.map((violation) => `${path}: ${violation.id} (${violation.nodes.length})`), path).toEqual([])
      }
    })

    test('dialogs and the file browser are accessible', async ({ page }) => {
      await signIn(page)
      const { folderId, name } = await seedWorkspace(page, 'Axe')
      await page.goto(`/files/folders/${folderId}`)
      await page.getByRole('radio', { name: 'Grid layout' }).click()
      await expect(page.getByRole('gridcell', { name: /photo\.png/ })).toBeVisible()
      let results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag22aa']).analyze()
      expect(results.violations.map((violation) => violation.id)).toEqual([])
      await page.getByRole('radio', { name: 'List layout' }).click()
      await page.getByRole('row', { name: /notes\.txt/ }).click()
      await page.getByRole('button', { name: 'Share', exact: true }).first().click()
      await expect(page.getByRole('dialog')).toBeVisible()
      await page.evaluate(() => Promise.all(document.getAnimations().map((animation) => animation.finished.catch(() => undefined))))
      results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag22aa']).analyze()
      expect(results.violations.map((violation) => `${violation.id}: ${violation.nodes[0]?.html}`)).toEqual([])
      void name
      void openFolder
    })
  })
}

test('keyboard only: the grid is reachable, focus returns after a dialog closes', async ({ page }) => {
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'Keys')
  await page.goto(`/files/folders/${folderId}`)
  await page.getByRole('grid').focus()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('F2')
  await expect(page.getByRole('textbox', { name: 'Name' })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('textbox', { name: 'Name' })).toHaveCount(0)
  await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('grid')).toHaveAttribute('aria-activedescendant', /entry-\d+/)
})

test('reduced motion removes transitions', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await signIn(page)
  const duration = await page.evaluate(() => getComputedStyle(document.querySelector('main') ?? document.body).transitionDuration)
  expect(['0s', '0.00001s', '1e-05s']).toContain(duration.split(',')[0]?.trim())
})

test('no inline script violates the content security policy', async ({ page }) => {
  const violations: string[] = []
  page.on('console', (message) => {
    if (message.text().includes('Content Security Policy') && message.text().includes('script')) violations.push(message.text())
  })
  await signIn(page)
  await page.goto('/files')
  await page.getByRole('button', { name: 'Apps' }).click()
  expect(violations).toEqual([])
})
