import { readFileSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { putFile, row, seedWorkspace, signIn, unique } from './helpers'

test('Drive saves and reopens the selected slide’s native transition', async ({ page }) => {
  test.skip(process.env.E2E_REAL !== '1', 'Requires authenticated Drive and DeckCraft')
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'Transitions')
  const folder = `/files/folders/${folderId}`
  const name = `${unique('transitions')}.pptx`
  await putFile(page, folderId, name, readFileSync('resources/e2e/fixtures/deck-quartalsbericht.pptx'), 'application/vnd.openxmlformats-officedocument.presentationml.presentation')
  await page.goto(folder)
  const open = async () => {
    await row(page, name).getByRole('button', { name, exact: true }).click()
    await expect(page.getByTestId('slide-thumb-1')).toBeVisible({ timeout: 90_000 })
    await page.getByTestId('slide-thumb-1').click()
    await expect(page.getByTestId('engine-status-slide')).toContainText('Slide 2 of')
    await page.getByRole('button', { name: 'Slide transition', exact: true }).click()
  }
  const panel = page.getByTestId('slide-transition')
  const control = (label: string) => panel.getByRole('button', { name: label, exact: true })
  const choose = async (label: string, value: string) => {
    await control(label).click()
    await page.getByRole('menuitem', { name: value, exact: true }).click()
    await expect(page.getByRole('menu')).toHaveCount(0)
  }
  await open()
  await choose('Effect', 'Push')
  await choose('Effect option', 'Right')
  await panel.getByLabel('Duration (ms)').fill('1370')
  const [saved] = await Promise.all([
    page.waitForResponse((response) => /\/office\/\d+\/bytes$/.test(new URL(response.url()).pathname) && response.request().method() === 'PUT'),
    control('Apply to this slide').click(),
  ])
  expect(saved.ok()).toBe(true)
  await page.getByRole('button', { name: 'Back to Files' }).click()
  await page.waitForURL((url) => url.pathname === folder)
  await open()
  await expect(control('Effect')).toHaveText('Push')
  await expect(control('Effect option')).toHaveText('Right')
  await expect(panel.getByLabel('Duration (ms)')).toHaveValue('1370')
})
