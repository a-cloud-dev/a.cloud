import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join, normalize, resolve } from 'node:path'
import { expect, type Page } from '@playwright/test'

export type Shelf = { name: string; add: (page: Page) => Promise<void>; trust: (page: Page) => Promise<void>; turnTo: (edition: string) => void; close: () => void }

export async function addRegistry(page: Page, name: string, url: string, key: string): Promise<void> {
  await page.getByRole('button', { name: 'Add source' }).click()
  const dialog = page.getByRole('dialog', { name: 'Add source' })
  await dialog.getByLabel('Name', { exact: true }).fill(name)
  await dialog.getByLabel('Address of the list').fill(url)
  await dialog.getByLabel('Public key').fill(key)
  await dialog.getByRole('button', { name: 'Add source' }).click()
  await expect(dialog).toBeHidden()
}

export async function openShelf(title: string, writer: string, given: Record<string, string> = {}): Promise<Shelf> {
  const name = `${title} ${Date.now().toString(36)}`
  const directory = mkdtempSync(join(tmpdir(), 'acloud-shelf-'))
  const server = createServer((request, response) => {
    try {
      response.end(readFileSync(join(directory, normalize(new URL(request.url ?? '/', 'http://local').pathname))))
    } catch {
      response.writeHead(404).end()
    }
  })
  await new Promise<void>((ready) => server.listen(0, '127.0.0.1', ready))
  const address = server.address()
  if (address === null || typeof address === 'string') throw new Error('the registry has no port')
  const base = `http://127.0.0.1:${address.port}`
  execFileSync('cargo', ['test', '--locked', '-p', 'acloud', '--test', 'suite', writer, '--', '--ignored'], {
    cwd: resolve(import.meta.dirname, '../../..'),
    env: { ...process.env, ...given, ACLOUD_E2E_REGISTRY: directory, ACLOUD_E2E_REGISTRY_URL: base },
    stdio: 'inherit',
  })
  return {
    name,
    add: async (page) => {
      await page.goto('/admin/store')
      await page.getByRole('tab', { name: /^Sources/ }).click()
      await addRegistry(page, name, `${base}/index.json`, readFileSync(join(directory, 'public.key'), 'utf8'))
      await expect(page.getByText(name, { exact: true })).toBeVisible()
    },
    trust: async (page) => {
      await page.getByRole('tab', { name: /^Trust and permissions/ }).click()
      const trust = page.getByRole('switch', { name: `Trust components from ${name}` })
      await trust.click()
      await expect(trust).toBeChecked()
    },
    turnTo: (edition) => ['index.json', 'index.json.sig', 'public.key'].forEach((file) => copyFileSync(join(directory, edition, file), join(directory, file))),
    close: () => {
      server.close()
      rmSync(directory, { recursive: true, force: true })
    },
  }
}

export async function install(page: Page, id: string): Promise<void> {
  await page.goto(`/store/apps/${id}?install=true`)
  await page.getByRole('dialog').getByRole('button', { name: /^Install/ }).click()
  await expect(page.getByRole('link', { name: 'Manage' })).toBeVisible({ timeout: 120_000 })
}

export async function shoot(page: Page, pathOf: (name: string) => string, name: string) {
  for (const scheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: scheme })
    for (const [width, height] of [
      [1440, 900],
      [375, 812],
    ] as const) {
      await page.setViewportSize({ width, height })
      await page.screenshot({ path: pathOf(`${name}-${scheme}-${width}.png`) })
    }
  }
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.emulateMedia({ colorScheme: 'light' })
}
