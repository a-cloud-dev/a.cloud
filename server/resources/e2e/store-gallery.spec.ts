import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { createServer, type Server } from 'node:http'
import { tmpdir } from 'node:os'
import { join, normalize, resolve } from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { signIn } from './helpers'

test.use({ actionTimeout: 30_000 })
test.skip(process.env.E2E_REAL !== '1', 'needs the real server')

const REGISTRY = `Gallery fixtures ${Date.now().toString(36)}`

let directory = ''
let base = ''
let server: Server

test.beforeAll(async () => {
  test.setTimeout(600_000)
  directory = mkdtempSync(join(tmpdir(), 'acloud-gallery-'))
  server = createServer((request, response) => {
    try {
      response.end(readFileSync(join(directory, normalize(new URL(request.url ?? '/', 'http://local').pathname))))
    } catch {
      response.writeHead(404).end()
    }
  })
  await new Promise<void>((ready) => server.listen(0, '127.0.0.1', ready))
  const address = server.address()
  if (address === null || typeof address === 'string') throw new Error('the registry has no port')
  base = `http://127.0.0.1:${address.port}`
  execFileSync('cargo', ['test', '--locked', '-p', 'acloud', '--test', 'suite', 'component_http::store_gallery::writes', '--', '--ignored'], {
    cwd: resolve(import.meta.dirname, '../..'),
    env: { ...process.env, ACLOUD_E2E_REGISTRY: directory, ACLOUD_E2E_REGISTRY_URL: base },
    stdio: 'inherit',
  })
})

test.afterAll(() => {
  server.close()
  rmSync(directory, { recursive: true, force: true })
})

async function addRegistry(page: Page) {
  await page.goto('/admin/store')
  await page.getByRole('tab', { name: /^Registries/ }).click()
  await page.getByLabel('Registry name').fill(REGISTRY)
  await page.getByLabel('Index URL').fill(`${base}/index.json`)
  await page.getByLabel('Ed25519 public key (hex)').fill(readFileSync(join(directory, 'public.key'), 'utf8'))
  await page.getByRole('button', { name: 'Add registry' }).click()
  await expect(page.getByText(REGISTRY, { exact: true })).toBeVisible()
}

async function shoot(page: Page, name: string) {
  for (const scheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: scheme })
    for (const [width, height] of [
      [1440, 900],
      [375, 812],
    ] as const) {
      await page.setViewportSize({ width, height })
      await page.screenshot({ path: test.info().outputPath(`${name}-${scheme}-${width}.png`) })
    }
  }
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.emulateMedia({ colorScheme: 'light' })
}

test('the pictures of an app scroll in one row and open large', async ({ page }) => {
  test.setTimeout(300_000)
  await signIn(page)
  await addRegistry(page)

  await page.goto('/store/apps/desk-lamps')
  const gallery = page.getByRole('group', { name: 'Screenshots' })
  const opener = gallery.getByRole('button', { name: 'Open picture 1 of 4' })
  await expect(opener).toBeVisible()
  await expect(gallery.getByRole('button', { name: 'Next picture' })).toBeVisible()
  await expect(gallery.getByRole('button', { name: 'Previous picture' })).toHaveCount(0)
  await shoot(page, 'several')

  await gallery.getByRole('button', { name: 'Next picture' }).click()
  await expect(gallery.getByRole('button', { name: 'Previous picture' })).toBeVisible()

  await opener.focus()
  await page.keyboard.press('ArrowRight')
  await expect(gallery.getByRole('button', { name: 'Open picture 2 of 4' })).toBeFocused()
  await page.keyboard.press('Enter')
  const large = page.getByRole('dialog')
  await expect(large.getByRole('img')).toBeVisible()
  await page.keyboard.press('ArrowRight')
  await shoot(page, 'open')
  await page.keyboard.press('Escape')
  await expect(large).toHaveCount(0)

  await page.goto('/store/apps/one-picture')
  await expect(gallery.getByRole('button', { name: 'Open picture 1 of 1' })).toBeVisible()
  await expect(gallery.getByRole('button', { name: 'Next picture' })).toHaveCount(0)
  await shoot(page, 'single')
})
