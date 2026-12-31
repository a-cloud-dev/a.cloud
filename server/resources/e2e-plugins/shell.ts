import { expect, type Page } from '@playwright/test'
import { painted } from '../e2e/support/moments.ts'

export async function enter(page: Page, username = 'anna'): Promise<void> {
  await page.request.post('/__mock/reset')
  await page.goto('/login')
  await page.getByLabel('Username or email').fill(username)
  await page.getByLabel('Password', { exact: true }).fill('admin')
  await page.getByRole('button', { name: 'Sign in', exact: true }).press('Enter')
  await expect(page).toHaveURL(/\/files/)
}

export const requestLog = async (page: Page): Promise<string[]> => (await page.request.get('/__mock/plugins/log')).json()

export const update = (page: Page) => page.request.post('/__mock/plugins/update')

export async function updateArrives(page: Page): Promise<void> {
  const { pathname } = new URL(page.url())
  const told = page.waitForResponse((answer) => new URL(answer.url()).pathname === pathname && answer.request().headers()['x-inertia'] === 'true')
  await update(page)
  await told
  await painted(page)
}
