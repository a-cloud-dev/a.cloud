import { expect, test, type Page } from '@playwright/test'
import { signIn } from './helpers'
import { openShelf, shoot as shootAt, type Shelf } from './support/shelf'

test.use({ actionTimeout: 30_000 })
test.skip(process.env.E2E_REAL !== '1', 'needs the real server')

const STORE_PAGES = ['/store', '/store?section=installed', '/store?section=updates', '/store?category=tools']

let shelf: Shelf

test.beforeAll(async () => {
  test.setTimeout(900_000)
  shelf = await openShelf('Settings fixtures', 'component_http::store_settings::writes')
})

test.afterAll(() => shelf.close())

const shoot = (page: Page, name: string) => shootAt(page, (file) => test.info().outputPath(file), name)

async function install(page: Page, id: string) {
  await page.goto(`/store/apps/${id}?install=true`)
  await page.getByRole('dialog').getByRole('button', { name: /^Install/ }).click()
  await expect(page.getByRole('link', { name: 'Manage' })).toBeVisible({ timeout: 120_000 })
}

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
