import { expect, test, type Page } from '@playwright/test'
import { painted } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'

const start = async (page: Page, width: number) => {
  await page.setViewportSize({ width, height: 740 })
  await page.clock.setFixedTime(new Date(2027, 0, 5, 10, 0))
  await enter(page)
  await page.goto('/apps/easel/when')
  await expect(page.getByText('Told: nothing')).toBeVisible()
}

const local = (...parts: [number, number, number, number, number]) => new Date(...parts).toISOString()

for (const width of [1200, 375])
  test(`a named moment is one press, any other has a day and a time, on ${width} pixels`, async ({ page }) => {
    await start(page, width)
    const button = page.getByRole('button', { name: 'Send later' })
    await button.click()
    await expect(page.getByRole('menuitem')).toHaveText(['In 20 minutes10:20', 'Tomorrow morningWed, 08:00', 'In ten daysJan 15, 13:00', 'Day and time'])
    await page.getByRole('menuitem', { name: /In 20 minutes/ }).click()
    await expect(page.getByText(`Told: send ${local(2027, 0, 5, 10, 20)}`)).toBeVisible()

    await button.click()
    await page.getByRole('menuitem', { name: 'Day and time' }).click()
    const dialog = page.getByRole('dialog', { name: 'Send later' })
    await expect(dialog.getByLabel('Day', { exact: true })).toHaveValue('01/06/2027')
    await dialog.getByLabel('Day', { exact: true }).fill('01/08/2027')
    await dialog.getByLabel('Time').fill('16:45')
    await dialog.getByLabel('Time').press('Enter')
    await dialog.getByRole('button', { name: 'Send later' }).click()
    await expect(page.getByText(`Told: send ${local(2027, 0, 8, 16, 45)}`)).toBeVisible()
    await expect(dialog).toHaveCount(0)
    await expect(button).toBeFocused()
  })

test('a moment that has passed cannot be chosen', async ({ page }) => {
  await start(page, 1200)
  await page.getByRole('button', { name: 'Remind me' }).click()
  await page.getByRole('menuitem', { name: 'Day and time' }).click()
  const dialog = page.getByRole('dialog', { name: 'Remind me' })
  await dialog.getByLabel('Day', { exact: true }).fill('01/05/2027')
  await dialog.getByLabel('Time').fill('9:59 AM')
  await dialog.getByLabel('Time').press('Enter')
  await expect(dialog.getByText('Choose a time that is still to come')).toBeVisible()
  await expect(dialog.getByRole('button', { name: 'Remind me' })).toBeDisabled()
  await dialog.getByLabel('Time').fill('10:01 AM')
  await dialog.getByLabel('Time').press('Enter')
  await dialog.getByLabel('Time').press('Enter')
  await expect(page.getByText(`Told: remind ${local(2027, 0, 5, 10, 1)}`)).toBeVisible()
})

test('a page opens it from a key, as a dialog with the same moments', async ({ page }) => {
  await start(page, 1200)
  await page.keyboard.press('b')
  const dialog = page.getByRole('dialog', { name: 'Snooze' })
  await expect(dialog.getByRole('listitem')).toHaveText(['In 20 minutes10:20', 'Tomorrow morningWed, 08:00', 'In ten daysJan 15, 13:00'])
  await page.keyboard.press('Escape')
  await expect(dialog).toHaveCount(0)
  await painted(page)
  await page.keyboard.press('b')
  await dialog.getByRole('button', { name: /Tomorrow morning/ }).click()
  await expect(page.getByText(`Told: back ${local(2027, 0, 6, 8, 0)}`)).toBeVisible()
  await expect(dialog).toHaveCount(0)
  await painted(page)
  await page.getByRole('button', { name: 'Come back' }).click()
  await dialog.getByRole('button', { name: 'Snooze' }).click()
  await expect(page.getByText(`Told: back ${local(2027, 0, 6, 8, 0)}`)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Come back' })).toBeFocused()
})
