import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { createServer, type Server } from 'node:http'
import { tmpdir } from 'node:os'
import { basename, join, resolve } from 'node:path'
import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Locator, type Page } from '@playwright/test'
import { signIn } from './helpers'

test.use({ actionTimeout: 30_000 })
test.skip(process.env.E2E_REAL !== '1', 'needs the real server and the plugin engine')

const PLUGINS = ['chain-front', 'chain-middle', 'chain-tail'] as const
const REGISTRY = `Engine fixtures ${Date.now().toString(36)}`
const shots = process.env.E2E_SHOTS
const MENU_WRAPPER = '<span data-slot="menu-trigger"'

let directory = ''
let base = ''
let server: Server
let index = 'index.json'

test.beforeAll(async () => {
  test.setTimeout(600_000)
  directory = mkdtempSync(join(tmpdir(), 'acloud-registry-'))
  server = createServer((request, response) => {
    const wanted = basename(request.url ?? '')
    const file = wanted.startsWith('index.json') ? wanted.replace('index.json', index) : wanted
    try {
      response.end(readFileSync(join(directory, file)))
    } catch {
      response.writeHead(404).end()
    }
  })
  await new Promise<void>((ready) => server.listen(0, '127.0.0.1', ready))
  const address = server.address()
  if (address === null || typeof address === 'string') throw new Error('the registry has no port')
  base = `http://127.0.0.1:${address.port}`
  execFileSync('cargo', ['test', '--locked', '-p', 'acloud', '--test', 'suite', 'component_http::export::', '--', '--ignored'], {
    cwd: resolve(import.meta.dirname, '../..'),
    env: { ...process.env, ACLOUD_E2E_REGISTRY: directory, ACLOUD_E2E_REGISTRY_URL: base },
    stdio: 'inherit',
  })
})

test.afterAll(() => {
  server.close()
  rmSync(directory, { recursive: true, force: true })
})

const tab = (page: Page, name: RegExp) => page.getByRole('tab', { name }).click()
const card = (page: Page, name: string) => page.getByRole('region', { name, exact: true })
const confirm = (page: Page, button: string) => page.getByRole('alertdialog').or(page.getByRole('dialog')).getByRole('button', { name: button, exact: true }).click()

async function syncRegistry(page: Page): Promise<void> {
  const synced = page.waitForResponse((response) => response.url().endsWith('/sync'))
  await page.locator('[data-slot="frame"]', { has: page.getByText(REGISTRY, { exact: true }) }).getByRole('button', { name: 'Sync' }).click()
  expect((await synced).status()).toBe(200)
}

async function answer(page: Page): Promise<{ status: number; body: string }> {
  const response = await page.request.get('/plugins/chain-front/api/lamp', { headers: { Accept: 'application/json' } })
  return { status: response.status(), body: await response.text() }
}

async function tabTo(page: Page, target: Locator): Promise<void> {
  await expect(target).toBeVisible()
  await expect(page.locator('[data-sonner-toast]')).toHaveCount(0)
  for (let steps = 0; steps < 200; steps += 1) {
    if (await target.evaluate((element) => element === document.activeElement)) return
    await page.keyboard.press('Tab')
  }
  await expect(target).toBeFocused()
}

async function press(page: Page, target: Locator): Promise<void> {
  await tabTo(page, target)
  await page.keyboard.press('Enter')
}

async function chooseByKeyboard(page: Page, plugin: string): Promise<void> {
  const label = `Version of ${plugin} in the next generation`
  await press(page, page.getByRole('button', { name: label }))
  const menu = page.getByRole('menu', { name: label })
  await expect(menu).toBeVisible()
  await expect(menu.locator(':focus')).toContainText('Not included')
  await page.keyboard.press('ArrowDown')
  await expect(menu.locator(':focus')).toContainText('1.0.0')
  await page.keyboard.press('Enter')
  await expect(menu).toHaveCount(0)
  await expect(page.getByRole('button', { name: label })).toContainText('1.0.0')
}

async function expectNoViolations(page: Page): Promise<void> {
  await page.evaluate(() => Promise.all(document.getAnimations().map((animation) => animation.finished.catch(() => undefined))))
  const results = await new AxeBuilder({ page }).include('[data-testid="engine-panel"]').withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze()
  const found = results.violations.flatMap((violation) => violation.nodes.filter((node) => !node.html.startsWith(MENU_WRAPPER)).map((node) => `${violation.id}: ${node.html}`))
  expect(found).toEqual([])
}

async function expectState(page: Page, plugin: string, ...states: string[]): Promise<void> {
  for (const name of [/^Installed/, /^Catalog/]) {
    await tab(page, name)
    for (const state of states) await expect(card(page, plugin).getByText(state, { exact: true })).toBeVisible()
  }
}

async function choose(page: Page, plugin: string, version: string): Promise<void> {
  const label = `Version of ${plugin} in the next generation`
  await page.getByRole('button', { name: label }).click()
  await page.getByRole('menu', { name: label }).getByText(new RegExp(`^${version.replaceAll('.', '\\.')} `)).click()
}

async function approveAll(page: Page): Promise<void> {
  const open = card(page, 'Review before activating').getByRole('button', { name: /^Approve:/ })
  for (let left = await open.count(); left > 0; left -= 1) {
    await open.first().click()
    await expect(open).toHaveCount(left - 1)
  }
}

async function shoot(page: Page, name: string): Promise<void> {
  if (!shots) return
  await expect(page.locator('[data-sonner-toast]')).toHaveCount(0)
  await page.evaluate(() => Promise.all(document.getAnimations().map((animation) => animation.finished.catch(() => undefined))))
  await page.screenshot({ path: join(shots, `${name}.png`) })
}

async function expectActive(page: Page, generation: number): Promise<void> {
  const status = card(page, 'Engine status')
  await expect(status.locator('dt:has-text("Active generation") + dd')).toHaveText(String(generation))
  await expect(status.locator('dt:has-text("Serving here") + dd')).toHaveText(String(generation))
}

test('an administrator installs, approves, activates, revokes and rolls back components', async ({ page }) => {
  test.setTimeout(300_000)
  await signIn(page)
  await page.goto('/admin/store')

  await test.step('add the registry and trust its key', async () => {
    await tab(page, /^Registries/)
    await page.getByLabel('Registry name').fill(`Gone ${REGISTRY}`)
    await page.getByLabel('Index URL').fill(`${base}/missing.json`)
    await page.getByLabel('Ed25519 public key (hex)').fill(readFileSync(join(directory, 'public.key'), 'utf8'))
    await page.getByRole('button', { name: 'Add registry' }).click()
    await expect(page.getByText(`Gone ${REGISTRY} was added, but its catalog could not be loaded. Sync to try again.`)).toBeVisible()
    await expect(page.getByText('registry returned HTTP 404', { exact: false })).toBeVisible()
    await page.getByLabel('Registry name').fill(REGISTRY)
    await page.getByLabel('Index URL').fill(`${base}/index.json`)
    await page.getByLabel('Ed25519 public key (hex)').fill(readFileSync(join(directory, 'public.key'), 'utf8'))
    await page.getByRole('button', { name: 'Add registry' }).click()
    await expect(page.getByText(REGISTRY, { exact: true })).toBeVisible()
    await tab(page, /^Plugin engine/)
    const trust = page.getByRole('switch', { name: `Trust components from ${REGISTRY}` })
    await trust.focus()
    await page.keyboard.press('Space')
    await expect(trust).toBeChecked()
  })

  await test.step('install from the catalog and switch on', async () => {
    await tab(page, /^Catalog/)
    for (const plugin of PLUGINS) {
      await card(page, plugin).getByRole('button', { name: 'Install' }).click()
      await expect(card(page, plugin).getByRole('button', { name: 'Install' })).toHaveCount(0)
    }
    await expectState(page, 'chain-tail', 'No version is active', 'Version 1.0.0 is ready to activate')
    await tab(page, /^Installed/)
    await expect(card(page, 'chain-tail').getByText('v1.0.0')).toHaveCount(0)
    await tab(page, /^Plugin engine/)
    for (const plugin of PLUGINS) {
      const power = page.getByRole('switch', { name: `Switch ${plugin} on` })
      await power.click()
      await expect(power).toBeChecked()
    }
  })

  await test.step('review, approve and activate with the keyboard only', async () => {
    for (const plugin of PLUGINS) await chooseByKeyboard(page, plugin)
    await press(page, page.getByRole('button', { name: 'Review changes' }))
    const review = card(page, 'Review before activating')
    await expect(review.getByText('This selection cannot be activated')).toBeVisible()
    await expect(review.getByText('vendor:unheard', { exact: true })).toBeVisible()
    await expect(review.getByText('Not supported', { exact: true })).toBeVisible()
    await expect(review.getByRole('button', { name: /^Allow: .*vendor:unheard/ })).toHaveCount(0)
    const activate = review.getByRole('button', { name: 'Activate', exact: true })
    await expect(activate).toBeDisabled()
    await press(page, review.getByRole('button', { name: 'Allow: chain-tail, acloud:platform/config' }))
    await expect(review.getByText('Allowed', { exact: true })).toBeVisible()
    const open = review.getByRole('button', { name: /^Approve:/ })
    for (let left = await open.count(); left > 0; left -= 1) {
      await press(page, open.first())
      await expect(open).toHaveCount(left - 1)
    }
    await expect(activate).toBeEnabled()
    await review.scrollIntoViewIfNeeded()
    await shoot(page, 'review-light')
    await press(page, activate)
    await expectActive(page, 1)
    expect(await answer(page)).toEqual({ status: 200, body: 'front>middle>tail:lamp' })
    await expectState(page, 'chain-tail', 'Version 1.0.0 is active')
    await tab(page, /^Plugin engine/)
  })

  await test.step('update one component and switch to it', async () => {
    index = 'upgrade.json'
    await tab(page, /^Registries/)
    await syncRegistry(page)
    await tab(page, /^Catalog/)
    await card(page, 'chain-tail').getByRole('button', { name: 'Update' }).click()
    await expect(card(page, 'chain-tail').getByRole('button', { name: 'Update' })).toHaveCount(0)
    await expectState(page, 'chain-tail', 'Version 1.0.0 is active', 'Version 1.0.1 is ready to activate')
    await shoot(page, 'staged-catalog-light')
    await tab(page, /^Installed/)
    await card(page, 'chain-tail').scrollIntoViewIfNeeded()
    await shoot(page, 'staged-installed-light')
    await page.emulateMedia({ colorScheme: 'dark' })
    await shoot(page, 'staged-installed-dark')
    await page.emulateMedia({ colorScheme: 'light' })
    await card(page, 'chain-tail').getByRole('link', { name: 'Review and activate' }).click()
    await expect(page.getByRole('tab', { name: 'Plugin engine' })).toHaveAttribute('aria-selected', 'true')
    await expect(card(page, 'Review before activating').getByText('New version: chain-tail')).toBeVisible()
    await approveAll(page)
    await card(page, 'Review before activating').getByRole('button', { name: 'Activate', exact: true }).click()
    await expectActive(page, 2)
    expect(await answer(page)).toEqual({ status: 200, body: 'front>middle>tail2:lamp' })
  })

  await test.step('show the page in light, dark and narrow', async () => {
    await page.evaluate(() => window.scrollTo(0, 0))
    await card(page, 'Engine status').scrollIntoViewIfNeeded()
    await shoot(page, 'engine-light')
    await expectNoViolations(page)
    await page.emulateMedia({ colorScheme: 'dark' })
    await page.reload()
    await expectActive(page, 2)
    await shoot(page, 'engine-dark')
    await expectNoViolations(page)
    await page.setViewportSize({ width: 375, height: 812 })
    await expect(card(page, 'Engine status')).toBeVisible()
    await shoot(page, 'engine-narrow')
    const overflow = await page.evaluate(() =>
      [...document.querySelectorAll('[data-slot="page"] *')]
        .filter((element) => !element.closest('[data-slot="tabs-list"]') && element.getBoundingClientRect().right > window.innerWidth + 1)
        .map((element) => `${element.tagName} ${element.getAttribute('class') ?? ''} ${element.textContent?.slice(0, 40) ?? ''}`),
    )
    expect(overflow).toEqual([])
    await card(page, 'Installed components').scrollIntoViewIfNeeded()
    await shoot(page, 'installed-narrow')
    await page.setViewportSize({ width: 1440, height: 900 })
    await page.emulateMedia({ colorScheme: 'light' })
  })

  await test.step('revoke a connection', async () => {
    const access = card(page, 'Current permissions and connections')
    const connections = access.getByRole('button', { name: /^Revoke: chain-middle → chain-tail/ })
    await expect(connections).toHaveCount(2)
    for (let left = 2; left > 0; left -= 1) {
      await connections.first().click()
      await expect(page.getByRole('alertdialog').or(page.getByRole('dialog'))).toBeVisible()
      await shoot(page, 'confirm-revoke')
      await confirm(page, 'Revoke')
      await expect(connections).toHaveCount(left - 1)
    }
    expect((await answer(page)).status).toBe(403)
  })

  await test.step('a rollback needs the connection, then restores the earlier generation', async () => {
    const history = card(page, 'Generations')
    await history.getByRole('button', { name: 'Roll back to generation 1' }).click()
    await confirm(page, 'Roll back')
    await expect(page.getByText('The engine refused this. The earlier generation keeps running.')).toBeVisible()
    await choose(page, 'chain-tail', '1.0.0')
    await page.getByRole('button', { name: 'Review changes' }).click()
    await approveAll(page)
    await history.getByRole('button', { name: 'Roll back to generation 1' }).click()
    await confirm(page, 'Roll back')
    await expectActive(page, 3)
    expect(await answer(page)).toEqual({ status: 200, body: 'front>middle>tail:lamp' })
    await expectState(page, 'chain-tail', 'Version 1.0.0 is active', 'Version 1.0.1 is ready to activate')
  })
})
