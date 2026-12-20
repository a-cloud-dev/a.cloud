import { readFile } from 'node:fs/promises'
import { extname, resolve, sep } from 'node:path'
import { expect, test } from '@playwright/test'
import { signIn } from './helpers'

const DIST = process.env.E2E_DESIGN_ENGINE_DIST
const ASSET = '/plugin-assets/design/1.0.0/assets/'
const entryId = 83
const edit = `/files/${entryId}/edit/design`
const mime = 'application/vnd.figcraft+zip'
const contentTypes: Readonly<Record<string, string>> = { '.js': 'application/javascript', '.wasm': 'application/wasm', '.json': 'application/json' }
const csp = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'"

test('a.cloud native design creates, renames and reopens actual FigCraft WASM layers without an iframe', async ({ page }) => {
  test.skip(!DIST || process.env.E2E_REAL === '1', 'Uses the real design WASM distribution and fixture-backed a.cloud Drive endpoints')
  if (!DIST) return
  const root = resolve(DIST)
  let bytes = await readFile('tests/fixtures/design/blank.figcraft')
  let revision = 'r-first'
  const native = {
    file: { id: entryId, name: 'Board.figcraft', isDir: false, size: bytes.length, mime, etag: revision, modifiedAt: 1, createdAt: 1, trashedAt: null, owner: { id: 1, displayName: 'Ada Admin', username: 'admin' }, modifiedBy: null, canEdit: true, canDelete: true, canShare: true, isMount: false, isStarred: false, isShared: false, hasThumbnail: false, place: null },
    parentId: 1, canEdit: true, serverTex: false,
    editor: { pluginId: 'design', pluginVersion: '1.0.0', id: 'design', title: 'Design', mode: 'engine', entry: 'assets/design-worker.js', iconUrl: null, extensions: ['.figcraft'], mimeTypes: [mime], capabilities: ['view', 'edit', 'acloud-design-engine-v1'], access: { state: 'available' } },
  }
  await signIn(page)
  await page.route(`**${edit}`, async (route) => {
    const response = await route.fetch({ url: new URL('/files', route.request().url()).href })
    const html = (await response.text()).replace(/(<script data-page="app" type="application\/json">)(.*?)(<\/script>)/, (_, open, raw, close) => {
      const current = JSON.parse(raw)
      current.component = 'plugins/Editor'
      current.url = edit
      current.props.view = { ...native, file: { ...native.file, etag: revision, size: bytes.length }, revision }
      return open + JSON.stringify(current) + close
    })
    await route.fulfill({ response, body: html })
  })
  await page.route(`**${ASSET}**`, async (route) => {
    const path = resolve(root, decodeURIComponent(new URL(route.request().url()).pathname.slice(ASSET.length)))
    if (!path.startsWith(root + sep)) return route.abort()
    await route.fulfill({ path, contentType: contentTypes[extname(path)] ?? 'application/octet-stream', headers: { 'content-security-policy': csp } })
  })
  await page.route(`**/files/${entryId}/content`, (route) => route.fulfill({ body: bytes, contentType: mime }))
  await page.route(`**/files/${entryId}/plugin-bytes?*`, (route) => {
    expect(route.request().method()).toBe('PUT')
    expect(new URL(route.request().url()).searchParams.get('revision')).toBe(revision)
    const updated = route.request().postDataBuffer()
    expect(updated?.subarray(0, 4).toString('hex')).toBe('504b0304')
    if (!updated) throw new Error('Design engine did not save bytes')
    bytes = Buffer.from(updated)
    revision = 'r-after-edit'
    return route.fulfill({ json: { ...native.file, etag: revision, size: bytes.length } })
  })
  await page.goto(edit)
  const editor = page.locator('[data-native-design]')
  await expect(editor).toBeVisible({ timeout: 60_000 })
  await expect(page.locator('iframe')).toHaveCount(0)
  await editor.getByRole('button', { name: 'Add rectangle' }).click()
  const name = editor.getByRole('textbox', { name: 'Layer name' })
  await expect(name).toBeEditable()
  await name.fill('Ship from suite components')
  await name.press('Enter')
  const layer = editor.getByRole('treeitem', { name: /Ship from suite components/ })
  await expect(layer).toBeVisible()
  const canvas = editor.getByRole('region', { name: 'Design canvas' })
  await canvas.focus()
  await page.keyboard.press('h')
  await expect(editor.getByLabel('Hand', { exact: true })).toHaveAttribute('aria-checked', 'true')
  await page.keyboard.press('v')
  await expect(editor.getByLabel('Select', { exact: true })).toHaveAttribute('aria-checked', 'true')
  await page.keyboard.press('Equal')
  await expect(editor.getByLabel('Canvas zoom relative to fit', { exact: true })).toHaveText('125%')
  await page.keyboard.press('0')
  await expect(editor.getByLabel('Canvas zoom relative to fit', { exact: true })).toHaveText('100%')

  await editor.getByRole('button', { name: 'Lock Ship from suite components', exact: true }).click()
  await expect(layer).toHaveAttribute('aria-description', 'Locked layer')
  await expect(name).not.toBeEditable()
  await editor.getByRole('button', { name: 'Unlock Ship from suite components', exact: true }).click()
  await expect(name).toBeEditable()
  await name.fill('Unsaved testing')
  await name.press('Escape')
  await expect(name).toHaveValue('Ship from suite components')
  const acknowledged = page.waitForResponse((response) =>
    response.request().method() === 'PUT' && new URL(response.url()).pathname === `/files/${entryId}/plugin-bytes`)
  await canvas.focus()
  await page.keyboard.press('Control+s')
  expect((await acknowledged).ok()).toBe(true)
  expect(revision).toBe('r-after-edit')
  await expect(page.getByRole('button', { name: 'Save', exact: true })).toBeDisabled()
  await page.reload()
  await expect(page.getByRole('treeitem', { name: /Ship from suite components/ })).toBeVisible({ timeout: 60_000 })
  await page.setViewportSize({ width: 390, height: 844 })
  const layersTrigger = editor.getByRole('button', { name: 'Layers', exact: true })
  await layersTrigger.click()
  const layers = page.getByRole('dialog', { name: 'Layers' })
  await layers.getByRole('treeitem', { name: 'Ship from suite components', exact: true }).click()
  await expect(layers).toBeHidden()
  await expect(layersTrigger).toBeFocused()
  const propertiesTrigger = editor.getByRole('button', { name: 'Properties', exact: true })
  await propertiesTrigger.click()
  const inspector = page.getByRole('dialog', { name: 'Properties' })
  await expect(inspector.getByRole('textbox', { name: 'Layer name' })).toHaveValue('Ship from suite components')
  await inspector.getByRole('button', { name: 'Close panel', exact: true }).click()
  await expect(inspector).toBeHidden()
  await expect(propertiesTrigger).toBeFocused()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390)

  if (process.env.E2E_DESIGN_SCREENSHOT) {
    await page.screenshot({ path: process.env.E2E_DESIGN_SCREENSHOT })
  }

})
