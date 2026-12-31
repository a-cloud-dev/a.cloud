import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { endedManagement, stopOfARemovedApp, unfinishedRun } from './support/stops'

const SHOTS = process.env.SHOTS
const SIZES = [
  { width: 1280, height: 900 },
  { width: 375, height: 812 },
]

async function shoot(page: Page, name: string): Promise<void> {
  for (const size of SIZES) {
    await page.setViewportSize(size)
    await expect(page.locator('body')).toHaveJSProperty('scrollWidth', size.width)
    if (!SHOTS) continue
    for (const colorScheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme })
      await page.screenshot({ path: `${SHOTS}/${name}-${size.width}-${colorScheme}.png`, animations: 'disabled' })
    }
  }
  await page.emulateMedia({ colorScheme: 'light' })
  await page.setViewportSize({ width: 1280, height: 900 })
}

test('an administrator makes a key, sees it once, takes it away and hands a stopped app back', async ({ page, cloud }) => {
  await page.goto('/admin/managers')
  await expect(page.getByRole('heading', { name: 'Managed from a file', level: 1 })).toBeVisible()
  await expect(page.getByText('No keys yet')).toBeVisible()
  await shoot(page, 'empty')

  await page.getByRole('button', { name: 'New key' }).click()
  const dialog = page.getByRole('dialog', { name: 'New key' })
  await dialog.getByLabel('Name of the program').fill('terraform-prod')
  await expect(dialog.getByLabel('Name of the key')).toHaveCount(0)
  await dialog.getByLabel('Allow new permissions').check()
  await dialog.getByLabel('May take over apps that are already set up').check()
  await shoot(page, 'new')
  await dialog.getByRole('button', { name: 'Create key' }).click()
  const made = page.getByRole('dialog', { name: 'Key created' })
  const secret = await made.getByLabel('Key', { exact: true }).inputValue()
  expect(secret.length).toBeGreaterThan(40)
  await shoot(page, 'made')
  await made.getByRole('button', { name: 'Close' }).last().click()

  stopOfARemovedApp(cloud.databaseUrl, { id: 'harbour', name: 'Harbour' }, 'It sent mail to the wrong people')
  endedManagement(cloud.databaseUrl, { id: 'lighthouse', name: 'Lighthouse' }, 'terraform-prod')
  unfinishedRun(cloud.databaseUrl, 'terraform-prod', 'office')
  await page.reload()
  expect(await page.content()).not.toContain(secret)
  const keys = page.getByRole('list', { name: 'Keys of terraform-prod' })
  await expect(keys.getByText('terraform-prod')).toBeVisible()
  await expect(keys.getByText('takes over existing apps')).toBeVisible()
  await expect(page.getByText('It sent mail to the wrong people')).toBeVisible()
  await shoot(page, 'keys')

  await keys.getByRole('button', { name: 'Revoke' }).click()
  const revoke = page.getByRole('dialog', { name: 'Revoke the key terraform-prod?' })
  await revoke.getByLabel('Reason').fill('The build server is gone')
  await revoke.getByRole('button', { name: 'Revoke' }).click()
  await expect(keys.getByText('Revoked')).toBeVisible()
  await expect(keys.getByRole('button', { name: 'Revoke' })).toHaveCount(0)

  const runs = page.getByRole('list', { name: 'What terraform-prod is setting up' })
  await runs.getByRole('button', { name: 'End' }).click()
  await page.getByRole('dialog', { name: 'End setting up “office”?' }).getByRole('button', { name: 'End' }).click()
  await expect(runs).toHaveCount(0)

  const ended = page.getByRole('list', { name: 'No longer set up by a program' })
  await expect(ended.getByText('Lighthouse')).toBeVisible()
  await ended.getByRole('button', { name: 'Allow again' }).click()
  await expect(ended).toHaveCount(0)

  await page.getByRole('button', { name: 'Hand back' }).click()
  await page.getByRole('dialog', { name: 'Hand Harbour back?' }).getByRole('button', { name: 'Hand back' }).click()
  await expect(page.getByText('It sent mail to the wrong people')).toHaveCount(0)
})

test.describe('in German', () => {
  test.use({ locale: 'de-DE' })

  test('the page of the keys speaks German', async ({ page }) => {
    await page.goto('/admin/managers')
    await expect(page.getByRole('heading', { name: 'Aus einer Datei verwaltet', level: 1 })).toBeVisible()
    await page.getByRole('button', { name: 'Neuer Schlüssel' }).first().click()
    await expect(page.getByRole('dialog', { name: 'Neuer Schlüssel' }).getByLabel('Name des Programms')).toBeVisible()
    await shoot(page, 'neu')
  })
})
