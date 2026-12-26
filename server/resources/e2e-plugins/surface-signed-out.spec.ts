import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const WORDS = 'Dear Lea, the pier is open.'
const drawing = (page: Page) => page.frameLocator('iframe[title="Drawing"]')
const body = (page: Page) => drawing(page).getByRole('textbox', { name: 'Body' })

test('whoever writes in a surface keeps the words when a file is asked for after the sign-in ended', async ({ page, context }) => {
  await enter(page)
  await page.goto('/apps/easel')
  await body(page).click()
  await page.keyboard.press('ControlOrMeta+a')
  await page.keyboard.type(WORDS)
  await page.route('**/apps/easel/files/sample', (route) => route.fulfill({ status: route.request().headers().accept === 'application/json' ? 401 : 200, body: 'the page of the sign-in' }))

  await drawing(page).getByRole('button', { name: 'Read' }).press('Enter')
  await expect(page.getByText('You are signed out')).toBeVisible()
  await expect(page.getByText('the page of the sign-in')).toHaveCount(0)
  await expect(body(page)).toHaveText(WORDS)

  const opened = context.waitForEvent('page')
  await page.getByRole('button', { name: 'Sign in' }).click()
  await expect(await opened).toHaveURL(/\/apps\/easel$/)
  await expect(body(page)).toHaveText(WORDS)
})

test('a surface whose document is gone says that the app was updated and reloads the page', async ({ page }) => {
  await enter(page)
  await page.route('**/plugin-surface/**', (route) => route.fulfill({ status: 404, body: 'Not found' }))
  await page.goto('/apps/easel')

  const notice = page.getByRole('alert')
  await expect(notice.getByText('This app was updated')).toBeVisible()
  await expect(notice.getByText('Keep your work and reload the page.')).toBeVisible()
  await page.unroute('**/plugin-surface/**')
  await notice.getByRole('button', { name: 'Reload the page' }).click()
  await expect(body(page)).toBeVisible()
})

test('a surface in a floating window leads to the sign-in too', async ({ page }) => {
  await enter(page)
  await page.route('**/plugin-surface/**', (route) => route.fulfill({ status: 401, body: 'Signed out' }))
  await page.goto('/apps/easel/timer')
  await page.getByRole('button', { name: 'Start the tea timer' }).click()

  const tea = page.getByRole('dialog', { name: 'Tea timer' })
  await expect(tea.getByRole('alert').getByText('You are signed out')).toBeVisible()
  await expect(tea.getByRole('link', { name: 'Sign in' })).toHaveAttribute('href', /\/apps\/easel\/timer$/)
})
