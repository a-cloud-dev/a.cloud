import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { createServer, type Server } from 'node:http'
import { tmpdir } from 'node:os'
import { basename, join, resolve } from 'node:path'
import { expect, test } from '@playwright/test'
import { signIn } from './helpers'

test.use({ actionTimeout: 30_000 })
test.skip(process.env.E2E_REAL !== '1' || !process.env.ACLOUD_PAGE_PACKAGE, 'needs the real server and a package built with tests/fixtures/page-probe/build.sh')

const REGISTRY = `Page fixtures ${Date.now().toString(36)}`

let directory = ''
let base = ''
let server: Server

test.beforeAll(async () => {
  test.setTimeout(600_000)
  directory = mkdtempSync(join(tmpdir(), 'acloud-pages-'))
  server = createServer((request, response) => {
    try {
      response.end(readFileSync(join(directory, basename(request.url ?? ''))))
    } catch {
      response.writeHead(404).end()
    }
  })
  await new Promise<void>((ready) => server.listen(0, '127.0.0.1', ready))
  const address = server.address()
  if (address === null || typeof address === 'string') throw new Error('the registry has no port')
  base = `http://127.0.0.1:${address.port}`
  execFileSync('cargo', ['test', '--locked', '-p', 'acloud', '--test', 'suite', 'component_http::pages::writes', '--', '--ignored'], {
    cwd: resolve(import.meta.dirname, '../..'),
    env: { ...process.env, ACLOUD_E2E_REGISTRY: directory, ACLOUD_E2E_REGISTRY_URL: base },
    stdio: 'inherit',
  })
})

test.afterAll(() => {
  server.close()
  rmSync(directory, { recursive: true, force: true })
})

test('the page of an installed plugin shows its table and its form changes it', async ({ page }) => {
  test.setTimeout(300_000)
  const failures: string[] = []
  page.on('pageerror', (error) => failures.push(error.message))
  page.on('console', (message) => {
    if (message.type() === 'error') failures.push(message.text())
  })
  await signIn(page)

  await test.step('add the registry, trust it and install from the store', async () => {
    await page.goto('/admin/store')
    await page.getByRole('tab', { name: /^Registries/ }).click()
    await page.getByLabel('Registry name').fill(REGISTRY)
    await page.getByLabel('Index URL').fill(`${base}/index.json`)
    await page.getByLabel('Ed25519 public key (hex)').fill(readFileSync(join(directory, 'public.key'), 'utf8'))
    await page.getByRole('button', { name: 'Add registry' }).click()
    await expect(page.getByText(REGISTRY, { exact: true })).toBeVisible()
    await page.getByRole('tab', { name: /^Plugin engine/ }).click()
    const trust = page.getByRole('switch', { name: `Trust components from ${REGISTRY}` })
    await trust.click()
    await expect(trust).toBeChecked()
    await page.goto('/store/apps/page-probe?install=true')
    await page.getByRole('dialog').getByRole('button', { name: /^Install/ }).click()
    await expect(page.getByRole('dialog')).toHaveCount(0)
  })

  await test.step('the page shows the table and saves through its form', async () => {
    await page.goto('/apps/page-probe')
    await expect(page.getByRole('heading', { name: 'Notes', exact: true })).toBeVisible()
    await expect(page.getByText('No notes yet')).toBeVisible()
    const logo = /\/apps\/page-probe\/logo\/[0-9a-f]{64}$/
    await expect(page.getByRole('banner').locator('img[src*="/apps/page-probe/logo/"]')).toHaveAttribute('src', logo)
    await page.getByRole('button', { name: 'Apps', exact: true }).click()
    const entry = page.getByRole('dialog').getByRole('link', { name: 'Page probe' })
    await expect(entry.locator('img')).toHaveAttribute('src', logo)
    await expect.poll(() => entry.locator('img').evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0)
    await page.screenshot({ path: test.info().outputPath('launcher.png') })
    await page.keyboard.press('Escape')
    const second = await page.context().newPage()
    await second.goto('/apps/page-probe')
    await expect(second.getByText('No notes yet')).toBeVisible()
    const title = page.getByLabel('Title')
    await page.getByRole('button', { name: 'Add' }).click()
    await expect(page.getByText('a note needs a title')).toBeVisible()
    await title.fill('Lamp')
    await page.getByRole('button', { name: 'Add' }).click()
    await expect(page.getByRole('link', { name: 'Lamp', exact: true })).toBeVisible()
    await expect(title).toHaveValue('')
    await page.screenshot({ path: test.info().outputPath('page.png') })
    await expect(second.getByRole('link', { name: 'Lamp', exact: true })).toBeVisible()
    await second.close()
    await page.getByRole('link', { name: 'Lamp', exact: true }).click()
    await expect(page.getByRole('heading', { name: 'Lamp', exact: true })).toBeVisible()
    await expect(page).toHaveURL(/\/apps\/page-probe\/\d+$/)

    const pixel = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64')
    await page.locator('input[type="file"]').setInputFiles({ name: 'dot.png', mimeType: 'image/png', buffer: pixel })
    await page.getByRole('button', { name: 'Attach' }).click()
    const picture = page.getByRole('img', { name: 'Picture' })
    await expect(picture).toHaveAttribute('src', /\/apps\/page-probe\/files\//)
    await expect.poll(() => picture.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBe(1)
  })

  expect(failures.filter((failure) => !failure.includes('422'))).toEqual([])
})
