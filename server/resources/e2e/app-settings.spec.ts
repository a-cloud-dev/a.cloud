import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { signIn } from './helpers'
import { shoot as shootWide, speakGerman } from './support/pictures'
import { managedByAProgram } from './support/stops'
import { install, openShelf, shoot as shootAt, type Shelf } from './support/shelf'

test.use({ actionTimeout: 30_000, world: 'app-settings' })

const STORE_PAGES = ['/store', '/store?section=installed', '/store?section=updates', '/store?category=tools']

let shelf: Shelf

test.beforeAll(async () => {
  test.setTimeout(900_000)
  shelf = await openShelf('Settings fixtures', 'component_http::store_settings::writes')
})

test.afterAll(() => shelf.close())

const shoot = (page: Page, name: string) => shootAt(page, (file) => test.info().outputPath(file), name)

const leftOf = (all: Element[]) => all.map((one) => Math.round(one.getBoundingClientRect().left))

async function startsAtOneEdge(page: Page, address: string) {
  await page.goto(address)
  const main = page.getByRole('main')
  await expect(main.locator('h1')).toBeVisible()
  const edges = {
    heading: await main.locator('[data-slot="page-head"]').evaluateAll(leftOf),
    content: await main.locator('[data-slot="tile"], [data-slot="card"], [data-slot="empty"]').evaluateAll(leftOf),
  }
  expect(edges.content.length, address).toBeGreaterThan(0)
  expect(edges.heading, address).toEqual(edges.heading.map(() => Math.min(...edges.content)))
  return edges.heading.length
}

test('an administrator enters what an installed app needs', async ({ page }) => {
  test.setTimeout(600_000)
  await signIn(page)
  await shelf.add(page)
  await shelf.trust(page)

  await install(page, 'mail')
  await expect(page.getByText('App mail still needs: Domain')).toHaveCount(1)
  await shoot(page, 'installed')

  await page.goto('/store?section=installed')
  await shoot(page, 'list')
  for (const width of [1440, 375]) {
    await page.setViewportSize({ width, height: 900 })
    let headings = 0
    for (const address of STORE_PAGES) headings += await startsAtOneEdge(page, address)
    expect(headings).toBeGreaterThanOrEqual(3)
  }
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/store?section=installed')
  await page.getByRole('link', { name: 'Enter now: App mail' }).last().click()
  const domain = page.getByLabel('Domain (required)')
  await expect(domain).toBeVisible()
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByText('Enter something here. The app needs it.')).toBeVisible()
  await expect(domain).toHaveAttribute('aria-invalid', 'true')
  await shoot(page, 'needed')

  await domain.fill('example.org')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Saved')).toBeVisible()
  await page.reload()
  await expect(domain).toHaveValue('example.org')
  await expect(page.getByRole('button', { name: 'Save' })).toBeDisabled()
  await page.goto('/store?section=installed')
  await expect(page.getByText('App mail still needs')).toHaveCount(0)

  await install(page, 'harbour')
  await page.goto('/admin/apps/harbour?tab=settings')
  await page.getByLabel('Harbour (required)').fill('Bremen')
  await page.getByLabel('Days ahead').fill('many')
  await page.getByRole('switch', { name: 'Show the moon' }).click()
  await page.getByRole('button', { name: /^Heights in/ }).click()
  await page.getByRole('menuitem', { name: 'Feet' }).or(page.getByRole('menuitemradio', { name: 'Feet' })).click()
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByText('Enter a whole number.')).toBeVisible()
  await shoot(page, 'kinds')
  await page.getByLabel('Days ahead').fill('14')
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByText('Saved')).toBeVisible()
  await page.reload()
  await expect(page.getByLabel('Days ahead')).toHaveValue('14')
  await expect(page.getByRole('switch', { name: 'Show the moon' })).not.toBeChecked()
  await expect(page.getByRole('button', { name: /^Heights in/ })).toContainText('Feet')
})

test('a managed app can only be looked at, and an administrator has two ways out', async ({ page, cloud }) => {
  managedByAProgram(cloud.databaseUrl, 'harbour', 'terraform-prod')
  await page.goto('/admin/apps/harbour?tab=settings')
  const main = page.getByRole('main')
  await expect(main.getByText('Managed by terraform-prod')).toBeVisible()
  await expect(main.getByText('The program has no valid key at the moment.')).toBeVisible()
  await expect(main.getByText('Bremen')).toBeVisible()
  await expect(main.getByRole('textbox')).toHaveCount(0)
  await expect(main.getByRole('switch')).toHaveCount(0)
  await expect(main.getByRole('button', { name: 'Save' })).toHaveCount(0)
  await shoot(page, 'managed-settings')
  await page.setViewportSize({ width: 375, height: 812 })
  await expect(page.locator('body')).toHaveJSProperty('scrollWidth', 375)
  await page.setViewportSize({ width: 1440, height: 900 })

  await page.goto('/admin/apps/harbour')
  await shoot(page, 'managed-permissions')
  await main.getByRole('button', { name: 'Withdraw: Read its settings' }).click()
  const withdraw = page.getByRole('dialog')
  await withdraw.getByLabel('Reason').fill('It reads too much')
  await withdraw.getByRole('button', { name: 'Withdraw' }).click()
  await expect(main.getByText('A permission was withdrawn')).toBeVisible()
  await expect(main.getByText(/^Read its settings, by .*It reads too much/)).toBeVisible()

  await main.getByRole('button', { name: 'Switch off in an emergency' }).click()
  const stop = page.getByRole('dialog')
  await stop.getByLabel('Reason').fill('It sends to the wrong people')
  await shoot(page, 'managed-stop')
  await stop.getByRole('button', { name: 'Switch off in an emergency' }).click()
  await expect(main.getByText(/It sends to the wrong people/)).toBeVisible()
  await expect(main.getByRole('button', { name: 'Switch off in an emergency' })).toHaveCount(0)
  await shoot(page, 'managed-stopped')
  await main.getByRole('button', { name: 'Hand back' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Hand back' }).click()
  await expect(main.getByText(/It sends to the wrong people/)).toHaveCount(0)

  await main.getByRole('button', { name: 'Set up by hand again' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Set up by hand again' }).click()
  await expect(main.getByText('terraform-prod no longer sets up this app.')).toBeVisible()
  await expect(main.getByRole('switch', { name: 'App harbour turned on' })).toBeVisible()
  await main.getByRole('button', { name: 'Allow again' }).click()
  await expect(main.getByText('terraform-prod no longer sets up this app.')).toHaveCount(0)
})

test.describe('in German', () => {
  test.use({ locale: 'de-DE' })

  test('a managed app and both ways out speak German', async ({ page, cloud }) => {
    await speakGerman(page, cloud.url)
    await page.goto('/admin/apps/harbour')
    const main = page.getByRole('main')
    await main.getByRole('button', { name: /^Erlauben: / }).click()
    await expect(main.getByRole('button', { name: /^Erlauben: / })).toHaveCount(0)
    const isOn = main.getByRole('switch', { name: 'Programm harbour eingeschaltet' })
    await isOn.click()
    await expect(isOn).toBeChecked()
    managedByAProgram(cloud.databaseUrl, 'harbour', 'terraform-prod')
    await page.reload()
    await expect(main.getByText('Verwaltet von terraform-prod')).toBeVisible()
    await shootWide(page, 'verwaltet-rechte')
    await page.goto('/admin/apps/harbour?tab=settings')
    await expect(main.getByText('Bremen')).toBeVisible()
    await shootWide(page, 'verwaltet-einstellungen')

    await main.getByRole('button', { name: 'Im Notfall abschalten' }).click()
    const stop = page.getByRole('dialog')
    await stop.getByLabel('Grund').fill('Verschickt an die falschen Leute')
    await shootWide(page, 'notfall')
    await stop.getByRole('button', { name: 'Im Notfall abschalten' }).click()
    await expect(main.getByText('Im Notfall abgeschaltet')).toBeVisible()
    await shootWide(page, 'abgeschaltet')
    await main.getByRole('button', { name: 'Zurückgeben' }).click()
    await page.getByRole('dialog').getByRole('button', { name: 'Zurückgeben' }).click()

    await page.goto('/admin/apps/harbour')
    const withdrawn = main.getByRole('button', { name: /^Entziehen: / }).first()
    await withdrawn.click()
    await page.getByRole('dialog').getByLabel('Grund').fill('Liest zu viel')
    await shootWide(page, 'entziehen')
    await page.getByRole('dialog').getByRole('button', { name: 'Entziehen' }).click()
    await expect(main.getByText('Eine Berechtigung wurde entzogen')).toBeVisible()
    await expect(main.getByText('Alle Berechtigungen dieser App sind abgeschaltet.')).toBeVisible()
    await shootWide(page, 'entzogen')
  })
})
