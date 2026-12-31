import { expect, test } from './fixtures'
import { shoot, speakGerman } from './support/pictures'
import { endedManagement, stopOfARemovedApp, unfinishedRun } from './support/stops'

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

  test('the page of the keys speaks German', async ({ page, cloud }) => {
    unfinishedRun(cloud.databaseUrl, 'terraform-prod', 'intranet')
    await speakGerman(page, cloud.url)
    await page.goto('/admin/managers')
    await expect(page.getByRole('heading', { name: 'Aus einer Datei verwaltet', level: 1 })).toBeVisible()
    const runs = page.getByRole('list', { name: 'Was terraform-prod gerade einrichtet' })
    await expect(runs.getByText('intranet')).toBeVisible()
    await expect(page.getByRole('link', { name: 'Übersicht' })).toBeVisible()
    await shoot(page, 'haengt')
    await runs.getByRole('button', { name: 'Beenden' }).click()
    await expect(page.getByRole('dialog')).toBeVisible()
    await shoot(page, 'haengt-beenden')
    await page.getByRole('dialog').getByRole('button', { name: 'Abbrechen' }).click()
    await page.getByRole('button', { name: 'Neuer Schlüssel' }).first().click()
    await expect(page.getByRole('dialog', { name: 'Neuer Schlüssel' }).getByLabel('Name des Programms')).toBeVisible()
    await shoot(page, 'neu')
  })
})
