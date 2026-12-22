import { execFileSync } from 'node:child_process'
import { resolve } from 'node:path'
import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'
import { PNG } from './helpers'

test.skip(process.env.E2E_REAL === '1', 'a page of the mock server')
test.use({ storageState: { cookies: [], origins: [] } })

test.beforeAll(() => {
  execFileSync('pnpm', ['exec', 'vite', 'build', '-c', 'vite.gallery.config.ts'], { cwd: resolve(import.meta.dirname, '../..'), stdio: 'ignore' })
})

async function open(page: Page, query = '') {
  await page.goto(`/components${query}`)
  await expect(page.getByRole('tree')).toBeVisible()
}

const row = (page: Page, name: string) => page.getByRole('treeitem', { name, exact: true })
const shape = (page: Page) => page.getByRole('treeitem').evaluateAll((items) => items.map((item) => `${item.getAttribute('aria-level')} ${item.getAttribute('aria-label')}`))
const said = (page: Page) => page.getByRole('log').getByRole('listitem').first()

test('the tree is walked with the arrow keys and opened with enter', async ({ page }) => {
  await open(page)
  await row(page, 'Welcome').focus()
  await page.keyboard.press('ArrowRight')
  await expect(row(page, 'First steps')).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('ArrowRight')
  await expect(row(page, 'Quiet hours')).toBeVisible()
  await page.keyboard.press('ArrowRight')
  await expect(row(page, 'Quiet hours')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(said(page)).toHaveText('open "quiet"')
  await expect(row(page, 'Quiet hours')).toHaveAttribute('aria-current', 'page')
  await page.keyboard.press('ArrowLeft')
  await expect(row(page, 'House rules')).toBeFocused()
  await page.keyboard.press('ArrowLeft')
  await expect(row(page, 'Quiet hours')).toHaveCount(0)
  await page.keyboard.press('End')
  await expect(row(page, 'Archive')).toBeFocused()
  await page.keyboard.press('Home')
  await expect(row(page, 'Welcome')).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(row(page, 'Welcome').getByRole('button', { name: 'Add child page' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(said(page)).toHaveText('add "home"')
})

test('shift and the arrow keys move, nest and take out a node that keeps the focus', async ({ page }) => {
  await open(page)
  await row(page, 'Archive').focus()
  await page.keyboard.press('Shift+ArrowUp')
  expect(await shape(page)).toEqual(['1 Welcome', '2 First steps', '2 House rules', '1 Team', '1 Archive', '1 Untitled'])
  await expect(row(page, 'Archive')).toBeFocused()
  await page.keyboard.press('Shift+ArrowUp')
  await page.keyboard.press('Shift+ArrowRight')
  await expect(said(page)).toHaveText('move {"key":"archive","parentKey":"home","beforeKey":null}')
  expect(await shape(page)).toEqual(['1 Welcome', '2 First steps', '2 House rules', '2 Archive', '1 Team', '1 Untitled'])
  await expect(row(page, 'Archive')).toBeFocused()
  await page.keyboard.press('Shift+ArrowLeft')
  expect(await shape(page)).toEqual(['1 Welcome', '2 First steps', '2 House rules', '1 Archive', '1 Team', '1 Untitled'])
  await expect(row(page, 'Archive')).toBeFocused()
})

test('dragging puts a node before, into or behind another one, never into itself', async ({ page }) => {
  await open(page)
  const drag = async (name: string, target: string, y: number) => row(page, name).dragTo(row(page, target), { targetPosition: { x: 60, y } })
  await drag('Archive', 'Welcome', 2)
  expect(await shape(page)).toEqual(['1 Archive', '1 Welcome', '2 First steps', '2 House rules', '1 Team', '1 Untitled'])
  await drag('Archive', 'House rules', 14)
  await expect(row(page, 'Quiet hours')).toBeVisible()
  expect(await shape(page)).toEqual(['1 Welcome', '2 First steps', '2 House rules', '3 Quiet hours', '3 Archive', '1 Team', '1 Untitled'])
  const before = await said(page).textContent()
  await drag('Welcome', 'Quiet hours', 14)
  await expect(said(page)).toHaveText(before ?? '')
  await drag('Welcome', 'Team', 26)
  await expect(said(page)).toHaveText('move {"key":"home","parentKey":null,"beforeKey":"draft"}')
})

test('children that are not there yet are asked for once when their parent opens', async ({ page }) => {
  await open(page)
  await row(page, 'Team').getByRole('button', { name: 'Expand' }).click()
  await expect(said(page)).toHaveText('load "team"')
  await expect(row(page, 'People')).toHaveAttribute('aria-level', '2')
  await expect(page.getByRole('log').getByText('load "team"')).toHaveCount(1)
})

test('the other shared components answer with keys, spans and a picture', async ({ page }) => {
  await open(page)
  await page.getByRole('button', { name: /^Planning/ }).focus()
  await page.keyboard.press('Shift+ArrowDown')
  await expect(said(page)).toHaveText(/^change \{"key":"plan","start":"2026-12-15T08:15:00.000Z"/)
  await page.getByRole('button', { name: 'Share', exact: true }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByRole('combobox', { name: 'Add people or groups' }).fill('ben')
  await page.getByRole('option', { name: /Ben Example/ }).getByRole('button').click()
  await expect(dialog.getByRole('button', { name: 'Role of Ben Example' })).toBeVisible()
  await dialog.getByRole('button', { name: 'Done' }).click()
  await expect(said(page)).toHaveText('add "ben"')
  await page.locator('input[type=file]').setInputFiles({ name: 'face.png', mimeType: 'image/png', buffer: PNG })
  await page.getByRole('dialog', { name: 'Adjust picture' }).getByRole('button', { name: 'Use picture' }).click()
  await expect(said(page)).toHaveText('cropped "data:image/jpeg;base64,"')
})

for (const theme of ['light', 'dark'] as const) {
  for (const lang of ['en', 'de'] as const) {
    test(`names, roles and structure are right: ${theme}, ${lang}`, async ({ page }) => {
      await open(page, `?theme=${theme}&lang=${lang}`)
      await expect(page.getByRole('grid').first()).toBeVisible()
      const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa']).disableRules(['color-contrast']).analyze()
      expect(results.violations.flatMap((violation) => violation.nodes.map((node) => `${violation.id}: ${node.html.slice(0, 200)}`))).toEqual([])
    })
  }
}
