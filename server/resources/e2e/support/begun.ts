import { expect, type Page } from '@playwright/test'
import { timePasses } from './moments'

export async function writeLetter(page: Page, subject: string): Promise<void> {
  await page.goto('/apps/letters/new')
  await page.getByLabel('Subject').fill(subject)
  await page.getByLabel('To', { exact: true }).fill('lena@example.com')
  await page.getByLabel('Text').fill('Shall we meet about the offer?')
  await page.getByRole('button', { name: 'Send', exact: true }).click()
  await expect(page).toHaveURL(/\/apps\/letters\/\d+$/)
}

const FIRST_MOMENT = 600

export const lookAt = async (page: Page): Promise<void> => {
  await expect(page.getByRole('button', { name: /^(Save|Send)$/ })).toBeVisible()
  await timePasses(page, FIRST_MOMENT)
}

export async function chooseDay(page: Page): Promise<void> {
  await lookAt(page)
  const day = page.getByLabel('Day', { exact: true })
  await day.fill('1/14/2027')
  await day.press('Tab')
  await expect(day).toHaveValue('01/14/2027')
}
