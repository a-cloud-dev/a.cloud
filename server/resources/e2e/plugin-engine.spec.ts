import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { createServer, type Server } from 'node:http'
import { tmpdir } from 'node:os'
import { basename, join, resolve } from 'node:path'
import AxeBuilder from '@axe-core/playwright'
import type { Locator, Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { signIn } from './helpers'
import { addRegistry } from './support/shelf'

test.use({ actionTimeout: 30_000, world: 'plugin-engine' })

const PROVIDERS_FIRST = ['chain-tail', 'chain-middle', 'chain-front'] as const
const REGISTRY = `Engine fixtures ${Date.now().toString(36)}`
const shots = process.env.E2E_SHOTS
const LEFT_OUT = 'Not included'
const MENU_WRAPPER = '<span data-slot="menu-trigger"'

let directory = ''
let base = ''
let server: Server
let index = 'unheard.json'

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
  await page.locator('[data-slot="frame"]', { has: page.getByText(REGISTRY, { exact: true }) }).getByRole('button', { name: 'Check now' }).click()
  await expect(page.getByText('List of apps checked', { exact: true })).toBeVisible()
}

async function answer(page: Page): Promise<{ status: number; body: string }> {
  const response = await page.request.get('/plugins/chain-front/api/lamp', { headers: { Accept: 'application/json' } })
  return { status: response.status(), body: await response.text() }
}

const nextKey = (page: Page) => (process.platform === 'darwin' && page.context().browser()?.browserType().name() === 'webkit' ? 'Alt+Tab' : 'Tab')

async function tabTo(page: Page, target: Locator): Promise<void> {
  await expect(target).toBeVisible()
  await expect(page.locator('[data-sonner-toast]')).toHaveCount(0)
  for (let steps = 0; steps < 200; steps += 1) {
    if (await target.evaluate((element) => element === document.activeElement)) return
    await page.keyboard.press(nextKey(page))
  }
  await expect(target).toBeFocused()
}

async function press(page: Page, target: Locator): Promise<void> {
  await tabTo(page, target)
  await page.keyboard.press('Enter')
}

async function chooseByKeyboard(page: Page, plugin: string, version: string): Promise<void> {
  const label = `Version of ${plugin}`
  await press(page, page.getByRole('button', { name: label }))
  const menu = page.getByRole('menu', { name: label })
  await expect(menu.locator(':focus')).toBeVisible()
  await page.keyboard.press('Home')
  await expect(menu.locator(':focus')).toContainText(LEFT_OUT)
  if (version !== LEFT_OUT) await page.keyboard.type(version)
  await expect(menu.locator(':focus')).toContainText(version)
  await page.keyboard.press('Enter')
  await expect(menu).toHaveCount(0)
  await expect(page.getByRole('button', { name: label })).toContainText(version)
}

async function expectNoViolations(page: Page): Promise<void> {
  await page.evaluate(() => Promise.all(document.getAnimations().map((animation) => animation.finished.catch(() => undefined))))
  const results = await new AxeBuilder({ page }).include('[data-testid="engine-panel"]').withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze()
  const found = results.violations.flatMap((violation) => violation.nodes.filter((node) => !node.html.startsWith(MENU_WRAPPER)).map((node) => `${violation.id}: ${node.html}`))
  expect(found).toEqual([])
}

async function installFromStore(page: Page, plugin: string, action: 'Install' | 'Update', version: string): Promise<void> {
  await page.goto(`/store/apps/${plugin}`)
  await page.getByRole('link', { name: `${action}: ${plugin}` }).click()
  const dialog = page.getByRole('dialog', { name: `${action} ${plugin}?` })
  await dialog.getByRole('button', { name: action, exact: true }).click()
  await expect(dialog).toHaveCount(0, { timeout: 90_000 })
  await expect(page.getByText(`Preparing ${plugin}`)).toHaveCount(0, { timeout: 90_000 })
  await expect(page.getByRole('link', { name: 'Manage' })).toBeVisible()
  await expect(page.getByRole('link', { name: `${action}: ${plugin}` })).toHaveCount(0)
  await expect(page.locator('dt:text-is("Version") + dd')).toHaveText(version)
}

async function syncFromIndex(page: Page, name: string): Promise<void> {
  index = name
  await page.goto('/admin/store')
  await syncRegistry(page)
}

async function openDetails(page: Page): Promise<void> {
  await press(page, page.getByRole('button', { name: 'Technical details' }))
}

async function openEngine(page: Page): Promise<void> {
  await page.goto('/admin/store?tab=engine')
  await openDetails(page)
}

async function shoot(page: Page, name: string): Promise<void> {
  if (!shots) return
  await expect(page.locator('[data-sonner-toast]')).toHaveCount(0)
  await page.evaluate(() => Promise.all(document.getAnimations().map((animation) => animation.finished.catch(() => undefined))))
  await page.screenshot({ path: join(shots, `${name}.png`) })
}

async function expectActive(page: Page, generation: number): Promise<void> {
  const status = card(page, 'Status of this server')
  await expect(status.locator('dt:has-text("Activated state") + dd')).toHaveText(String(generation))
  await expect(status.locator('dt:has-text("Running here") + dd')).toHaveText(String(generation))
}

test('an administrator installs, approves, activates, revokes and rolls back components', async ({ page }) => {
  test.setTimeout(300_000)
  await signIn(page)
  await page.goto('/admin/store')

  await test.step('add the registry and trust its key', async () => {
    await tab(page, /^Sources/)
    const key = readFileSync(join(directory, 'public.key'), 'utf8')
    await addRegistry(page, `Gone ${REGISTRY}`, `${base}/missing.json`, key)
    await expect(page.getByText('The source was added, but its list of apps could not be read. Try again with Check now.')).toBeVisible()
    await expect(page.getByText('the registry answered with HTTP 404', { exact: false })).toBeVisible()
    await addRegistry(page, REGISTRY, `${base}/index.json`, key)
    await expect(page.getByText(REGISTRY, { exact: true })).toBeVisible()
    await tab(page, /^Trust and permissions/)
    const trust = page.getByRole('switch', { name: `Trust apps from ${REGISTRY}` })
    await trust.focus()
    await page.keyboard.press('Space')
    await expect(trust).toBeChecked()
  })

  await test.step('the store refuses an app that asks for something unheard of', async () => {
    await page.goto('/store/apps/chain-tail?install=true')
    const dialog = page.getByRole('dialog', { name: 'Install chain-tail?' })
    await expect(dialog.getByText('This app cannot be installed: this server does not offer the permission vendor:unheard')).toBeVisible()
    await expect(dialog.getByRole('button', { name: 'Install', exact: true })).toBeDisabled()
  })

  await test.step('install from the store', async () => {
    await syncFromIndex(page, 'index.json')
    for (const plugin of PROVIDERS_FIRST) await installFromStore(page, plugin, 'Install', '1.0.0')
    await openEngine(page)
    await expectActive(page, 3)
    expect(await answer(page)).toEqual({ status: 200, body: 'front>middle>tail:lamp' })
  })

  await test.step('update one component from the store', async () => {
    await syncFromIndex(page, 'upgrade.json')
    await installFromStore(page, 'chain-tail', 'Update', '1.0.1')
    await openEngine(page)
    await expectActive(page, 4)
    expect(await answer(page)).toEqual({ status: 200, body: 'front>middle>tail2:lamp' })
  })

  await test.step('show the page in light, dark and narrow', async () => {
    await page.evaluate(() => window.scrollTo(0, 0))
    await card(page, 'Status of this server').scrollIntoViewIfNeeded()
    await shoot(page, 'engine-light')
    await expectNoViolations(page)
    await page.emulateMedia({ colorScheme: 'dark' })
    await page.reload()
    await openDetails(page)
    await expectActive(page, 4)
    await shoot(page, 'engine-dark')
    await expectNoViolations(page)
    await page.setViewportSize({ width: 375, height: 812 })
    await expect(card(page, 'Status of this server')).toBeVisible()
    await shoot(page, 'engine-narrow')
    await expect.poll(() => page.evaluate(() =>
      [...document.querySelectorAll('[data-slot="page"] *')]
        .filter((element) => !element.closest('[data-slot="tabs-list"]') && element.getBoundingClientRect().right > window.innerWidth + 1)
        .map((element) => `${element.tagName} ${element.getAttribute('class') ?? ''} ${element.textContent?.slice(0, 40) ?? ''}`),
    )).toEqual([])
    await card(page, 'Installed apps').scrollIntoViewIfNeeded()
    await shoot(page, 'installed-narrow')
    await page.setViewportSize({ width: 1440, height: 900 })
    await page.emulateMedia({ colorScheme: 'light' })
  })

  await test.step('revoke the connections and a permission', async () => {
    const access = card(page, 'Current permissions and connections')
    const connections = access.getByRole('button', { name: /^Revoke: chain-middle 1\.0\.0 uses chain-tail/ })
    await expect(connections).toHaveCount(2)
    for (let left = 2; left > 0; left -= 1) {
      await connections.first().click()
      await expect(page.getByRole('alertdialog').or(page.getByRole('dialog'))).toBeVisible()
      await shoot(page, 'confirm-revoke')
      await confirm(page, 'Revoke')
      await expect(connections).toHaveCount(left - 1)
    }
    expect((await answer(page)).status).toBe(403)
    const permission = access.getByRole('button', { name: 'Revoke: chain-tail: Read its settings' })
    await permission.click()
    await confirm(page, 'Revoke')
    await expect(permission).toHaveCount(0)
  })

  await test.step('a rollback without the connection is refused', async () => {
    await card(page, 'Earlier states').getByRole('button', { name: 'Go back to state 3' }).click()
    await confirm(page, 'Go back')
    await expect(page.getByText('This could not be applied. Everything runs on as before.')).toBeVisible()
    await expectActive(page, 4)
  })

  await test.step('review, approve and activate with the keyboard only', async () => {
    await openEngine(page)
    const review = card(page, 'Review before activating')
    const activate = review.getByRole('button', { name: 'Activate', exact: true })
    const refused = review.getByText('This selection cannot be activated')
    await chooseByKeyboard(page, 'chain-tail', LEFT_OUT)
    await press(page, page.getByRole('button', { name: 'Review changes' }))
    await expect(refused).toBeVisible()
    await expect(activate).toBeDisabled()
    await chooseByKeyboard(page, 'chain-tail', '1.0.0')
    await expect(activate).toBeDisabled()
    await press(page, page.getByRole('button', { name: 'Review changes' }))
    await expect(review.getByText('New version: chain-tail')).toBeVisible()
    await expect(refused).toHaveCount(0)
    const allow = review.getByRole('button', { name: 'Allow: chain-tail: Read its settings' })
    await press(page, allow)
    await expect(allow).toHaveCount(0)
    const open = review.getByRole('button', { name: /^Approve:/ })
    await expect(open).toHaveCount(1)
    await press(page, open)
    await expect(open).toHaveCount(0)
    await expect(activate).toBeEnabled()
    await review.scrollIntoViewIfNeeded()
    await shoot(page, 'review-light')
    await press(page, activate)
    await expectActive(page, 5)
    expect(await answer(page)).toEqual({ status: 200, body: 'front>middle>tail:lamp' })
  })

  await test.step('with the connection the rollback restores the earlier generation', async () => {
    await card(page, 'Earlier states').getByRole('button', { name: 'Go back to state 3' }).click()
    await confirm(page, 'Go back')
    await expectActive(page, 6)
    expect(await answer(page)).toEqual({ status: 200, body: 'front>middle>tail:lamp' })
  })
})
