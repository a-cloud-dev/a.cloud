import { expect, type Page } from '@playwright/test'
import { enter } from './shell.ts'

export async function openAsking(page: Page): Promise<void> {
  await page.clock.install()
  await enter(page)
  await page.goto('/apps/easel/asking')
}

export const inside = (page: Page) => page.frameLocator('iframe[title="Drawing"]')
export const press = (page: Page, name: string) => inside(page).getByRole('button', { name, exact: true })
export const answered = (page: Page) => inside(page).locator('output')
export const menu = (page: Page) => page.getByRole('menu', { name: 'Appointment' })

export const ready = (page: Page) => expect(answered(page)).toHaveText('"only right after a click or key press in the surface"')
