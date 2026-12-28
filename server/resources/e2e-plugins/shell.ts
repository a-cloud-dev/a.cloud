import { expect, type Page } from '@playwright/test'

export async function enter(page: Page, username = 'anna'): Promise<void> {
  await page.request.post('/__mock/reset')
  await page.goto('/login')
  await page.getByLabel('Username or email').fill(username)
  await page.getByLabel('Password', { exact: true }).fill('admin')
  await page.getByRole('button', { name: 'Sign in', exact: true }).press('Enter')
  await expect(page).toHaveURL(/\/files/)
}

export const requestLog = async (page: Page): Promise<string[]> => (await page.request.get('/__mock/plugins/log')).json()

export const painted = (page: Page): Promise<unknown> => page.evaluate(() => new Promise((drawn) => requestAnimationFrame(() => requestAnimationFrame(drawn))))

export const watchGaps = (page: Page): Promise<void> =>
  page.evaluate(() => {
    let last = performance.now()
    const seen = { max: 0 }
    const tick = (now: number) => {
      seen.max = Math.max(seen.max, now - last)
      last = now
      requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
    Object.assign(window, { gaps: seen })
  })
