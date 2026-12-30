import type { Page } from '@playwright/test'
import { sql } from '../../scripts/real-server'
import { expect, test } from './fixtures'
import { row, seedWorkspace, signIn } from './helpers'

const rule = (databaseUrl: string, key: string, value: string) => sql(databaseUrl, `INSERT INTO settings (key, value) VALUES ('${key}', '${value}') ON CONFLICT (key) DO UPDATE SET value = excluded.value`)

async function shareDialog(page: Page) {
  const { folderId } = await seedWorkspace(page, 'Links')
  await page.goto(`/files/folders/${folderId}`)
  await row(page, /notes\.txt/).click()
  await page.getByRole('button', { name: 'Share', exact: true }).first().click()
  return page.getByRole('dialog', { name: /Share “notes\.txt”/ })
}

async function anyoneWithTheLink(page: Page) {
  await page.getByRole('button', { name: 'General access' }).click()
  await page.getByRole('menuitem', { name: 'Anyone with the link' }).click()
}

test('a link is made where the server demands a password and an end', async ({ page, cloud }) => {
  await signIn(page)
  rule(cloud.databaseUrl, 'links.password_required', 'true')
  rule(cloud.databaseUrl, 'links.expiry_days', '7')
  const dialog = await shareDialog(page)

  await anyoneWithTheLink(page)

  await expect(dialog.getByText('Links on this server need a password.')).toBeVisible()
  await expect(dialog.getByText('Links end after 7 days unless you choose another date.')).toBeVisible()
  await dialog.getByLabel('New password').fill('open sesame')
  await dialog.getByRole('button', { name: 'Create link' }).click()
  await expect(dialog.getByRole('switch', { name: 'Protect with a password' })).toBeChecked()
  await expect(dialog.getByRole('switch', { name: 'Protect with a password' })).toBeDisabled()
  await expect(dialog.getByRole('textbox', { name: 'Link expires' })).not.toHaveValue('')
  rule(cloud.databaseUrl, 'links.password_required', 'false')
  rule(cloud.databaseUrl, 'links.expiry_days', '0')
})

test('a link offers no role that visitors do not get', async ({ page }) => {
  await signIn(page)
  const dialog = await shareDialog(page)

  await anyoneWithTheLink(page)

  await expect(dialog.getByRole('switch', { name: 'Protect with a password' })).toBeVisible()
  await expect(dialog.getByRole('region', { name: 'General access' }).getByText('Viewer', { exact: true })).toHaveCount(0)
})

for (const width of [320, 375]) {
  test(`a link that waits for its password fits ${width} px and says it is not made yet`, async ({ page, context, cloud }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write'])
    await signIn(page)
    rule(cloud.databaseUrl, 'links.password_required', 'true')
    const dialog = await shareDialog(page)
    await page.setViewportSize({ width, height: 800 })

    await anyoneWithTheLink(page)

    const make = await dialog.getByRole('button', { name: 'Create link' }).boundingBox()
    const done = await dialog.getByRole('button', { name: 'Done' }).boundingBox()
    if (!make || !done) throw new Error('the buttons are not shown')
    expect(Math.round(make.x + make.width)).toBeLessThanOrEqual(Math.round(done.x + done.width))
    await expect(dialog.getByText('The link is made when you set a password.')).toBeVisible()
    await expect(dialog.getByText('Only people with access can open with this link.')).toHaveCount(0)
    await dialog.getByRole('button', { name: 'Copy link' }).click()
    await expect(page.getByText('Link for people with access copied')).toBeVisible()
    rule(cloud.databaseUrl, 'links.password_required', 'false')
  })
}
